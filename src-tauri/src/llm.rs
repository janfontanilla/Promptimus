use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::Emitter;
use crate::prompts::{DetectionResult, OptimizationResult};

#[derive(Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<ResponseFormat>,
}

#[derive(Serialize)]
struct ResponseFormat {
    #[serde(rename = "type")]
    format_type: String,
}

#[derive(Deserialize)]
struct ChatStreamResponse {
    choices: Vec<StreamChoice>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: Delta,
}

#[derive(Deserialize)]
struct Delta {
    content: Option<String>,
}

#[derive(Serialize, Clone)]
struct StreamingPayload {
    chunk: String,
}

#[derive(Serialize, Clone)]
struct ErrorPayload {
    error: String,
}

// NEW: Two-stage event payloads
#[derive(Serialize, Clone)]
struct Stage1CompletePayload {
    detection: DetectionResult,
}

#[derive(Serialize, Clone)]
struct TwoStageCompletePayload {
    detection: DetectionResult,
    optimized: String,
    rationale: String,
    domain_used: String,
}

// Non-streaming API response structure
#[derive(Deserialize)]
struct NonStreamResponse {
    choices: Vec<NonStreamChoice>,
}

#[derive(Deserialize)]
struct NonStreamChoice {
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    content: String,
}

// NEW: Two-stage optimization with domain detection
#[tauri::command]
pub async fn optimize_text_two_stage(
    app: tauri::AppHandle,
    text: String,
    state: tauri::State<'_, crate::AppState>,
) -> Result<(), String> {
    // SECURITY: Check rate limiting first
    if let Err(e) = state.rate_limiter.check_and_update() {
        let error_msg = format!("Rate limit exceeded: {}", e);
        let _ = app.emit("llm-error", ErrorPayload { error: error_msg.clone() });
        return Err(error_msg);
    }

    // SECURITY: Validate input
    if let Err(e) = crate::validator::validate_prompt(&text) {
        let error_msg = format!("Invalid prompt: {}", e);
        let _ = app.emit("llm-error", ErrorPayload { error: error_msg.clone() });
        return Err(error_msg);
    }

    // SECURITY: Check for sensitive data
    if let Some(warning) = crate::validator::contains_sensitive_data(&text) {
        eprintln!("⚠️  Sensitive data detected: {}", warning);
        let error_msg = format!("Security warning: {}. Please remove sensitive information before optimizing.", warning);
        let _ = app.emit("llm-error", ErrorPayload { error: error_msg.clone() });
        return Err(error_msg);
    }

    // Try keychain first, fallback to AppState
    let api_key = crate::keychain::retrieve_api_key()
        .ok()
        .or_else(|| state.openai_api_key.lock().unwrap().clone())
        .ok_or_else(|| {
            let error_msg = "Groq API key not found. Please set your API key in Settings.".to_string();
            let _ = app.emit("llm-error", ErrorPayload { error: error_msg.clone() });
            error_msg
        })?;

    // Get selected mode and extract config data (can't hold mutex across await)
    let selected_mode = state.selected_mode.lock().unwrap().clone();

    let (stage1_prompt, model, temp_stage1, temp_stage2, confidence_threshold, default_domain) = {
        let prompt_manager = state.prompt_manager.lock().unwrap();
        let config = prompt_manager.get_config();

        let stage1 = if selected_mode == "auto" {
            prompt_manager.get_stage1_prompt(None).to_string()
        } else {
            prompt_manager.get_stage1_prompt(Some(&selected_mode)).to_string()
        };

        (
            stage1,
            config.settings.model.clone(),
            config.settings.temperature.stage1,
            config.settings.temperature.stage2,
            config.settings.confidence_threshold,
            config.settings.default_domain.clone(),
        )
    }; // Drop the lock here

    // STAGE 1: Domain Detection
    println!("🔍 Stage 1: Detecting domain and analyzing ambiguities...");

    let detection_result = execute_stage1_detection(
        &app,
        &api_key,
        &text,
        &stage1_prompt,
        &model,
        temp_stage1,
    ).await?;

    println!("✅ Stage 1 complete: Domain={}, Confidence={}%",
             detection_result.domain, detection_result.confidence);

    // Emit stage 1 completion event
    let _ = app.emit("stage1-complete", Stage1CompletePayload {
        detection: detection_result.clone(),
    });

    // Determine which domain to use
    let domain_to_use = if selected_mode == "auto" {
        // Use detected domain if confidence is high enough
        if detection_result.confidence >= confidence_threshold {
            detection_result.domain.clone()
        } else {
            println!("⚠️  Low confidence ({}%), using default domain", detection_result.confidence);
            default_domain.clone()
        }
    } else {
        // Use manually selected mode
        selected_mode.clone()
    };

    // STAGE 2: Domain-aware optimization
    println!("⚙️  Stage 2: Optimizing with domain '{}'...", domain_to_use);

    // Get stage2 prompt and domain name (lock only for this)
    let (stage2_prompt, domain_name) = {
        let prompt_manager = state.prompt_manager.lock().unwrap();
        (
            prompt_manager.get_stage2_prompt(&domain_to_use).to_string(),
            prompt_manager.get_domain_name(&domain_to_use),
        )
    }; // Drop lock

    let optimization_result = execute_stage2_optimization(
        &app,
        &api_key,
        &text,
        &stage2_prompt,
        &model,
        temp_stage2,
        &detection_result,
    ).await?;

    println!("✅ Stage 2 complete: Optimization finished");

    // Save to database history (don't fail if this errors)
    let history_entry = crate::database::PromptHistory {
        id: crate::database::generate_id(),
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64,
        original_text: text.clone(),
        optimized_text: optimization_result.optimized.clone(),
        domain: domain_name.clone(),
        confidence: detection_result.confidence as f32 / 100.0,
        rationale: optimization_result.rationale.clone(),
        application: "unknown".to_string(), // TODO: Detect actual application
        accepted: false, // Will be updated if user clicks "Accept"
    };

    if let Err(e) = state.database.save_optimization(&history_entry) {
        eprintln!("⚠️  Failed to save optimization to database: {}", e);
        // Don't fail the whole operation, just log the error
    } else {
        println!("💾 Optimization saved to database (ID: {})", history_entry.id);
    }

    // Emit final two-stage completion
    let _ = app.emit(
        "llm-complete",
        TwoStageCompletePayload {
            detection: detection_result.clone(),
            optimized: optimization_result.optimized.clone(),
            rationale: optimization_result.rationale.clone(),
            domain_used: domain_name,
        },
    );

    Ok(())
}

// MODIFIED: Keep existing optimize_text for backward compatibility, delegate to two-stage
#[tauri::command]
pub async fn optimize_text(
    app: tauri::AppHandle,
    text: String,
    state: tauri::State<'_, crate::AppState>,
) -> Result<(), String> {
    // Simply delegate to two-stage implementation
    optimize_text_two_stage(app, text, state).await
}

// Helper: Execute Stage 1 (detection) - non-streaming
async fn execute_stage1_detection(
    app: &tauri::AppHandle,
    api_key: &str,
    text: &str,
    system_prompt: &str,
    model: &str,
    temperature: f32,
) -> Result<DetectionResult, String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let user_prompt = format!("Analyze this text: \"{}\"", text);

    let request = ChatRequest {
        model: model.to_string(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: system_prompt.to_string(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: user_prompt,
            },
        ],
        stream: false, // Stage 1 doesn't need streaming
        temperature: Some(temperature),
        response_format: Some(ResponseFormat {
            format_type: "json_object".to_string(),
        }),
    };

    let response = client
        .post("https://api.groq.com/openai/v1/chat/completions")
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&request)
        .send()
        .await
        .map_err(|e| format!("Stage 1 request failed: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        let error_msg = format!("Stage 1 API error {}: {}", status, error_text);
        let _ = app.emit("llm-error", ErrorPayload { error: error_msg.clone() });
        return Err(error_msg);
    }

    // Parse non-streaming response
    let response_json: NonStreamResponse = response.json().await
        .map_err(|e| format!("Failed to parse stage 1 response: {}", e))?;

    let content = &response_json.choices.get(0)
        .ok_or("No choices in stage 1 response")?
        .message
        .content;

    println!("📥 Stage 1 raw response: {}", &content[..content.len().min(200)]);

    // Parse detection result
    let detection: DetectionResult = serde_json::from_str(content)
        .map_err(|e| {
            let error_msg = format!("Failed to parse detection JSON: {}\n\nResponse: {}", e, content);
            let _ = app.emit("llm-error", ErrorPayload { error: error_msg.clone() });
            error_msg
        })?;

    Ok(detection)
}

// Helper: Execute Stage 2 (optimization) - with streaming
async fn execute_stage2_optimization(
    app: &tauri::AppHandle,
    api_key: &str,
    text: &str,
    system_prompt: &str,
    model: &str,
    temperature: f32,
    detection_context: &DetectionResult,
) -> Result<OptimizationResult, String> {
    // Build enhanced user prompt with detection context
    let mut context_info = String::new();
    if !detection_context.detected_acronyms.is_empty() {
        context_info.push_str("\n\nIMPORTANT - Preserve these detected acronyms with their correct meanings:\n");
        for (acronym, meaning) in &detection_context.detected_acronyms {
            context_info.push_str(&format!("- {} = {}\n", acronym, meaning));
        }
    }

    let user_prompt = format!(
        "{}Improve this prompt: \"{}\"",
        context_info,
        text
    );

    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let request = ChatRequest {
        model: model.to_string(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: system_prompt.to_string(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: user_prompt,
            },
        ],
        stream: true, // Stage 2 uses streaming
        temperature: Some(temperature),
        response_format: Some(ResponseFormat {
            format_type: "json_object".to_string(),
        }),
    };

    let response = client
        .post("https://api.groq.com/openai/v1/chat/completions")
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&request)
        .send()
        .await
        .map_err(|e| {
            let error_msg = format!("Failed to send request to Groq: {}", e);
            let _ = app.emit(
                "llm-error",
                ErrorPayload {
                    error: error_msg.clone(),
                },
            );
            error_msg
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response
            .text()
            .await
            .unwrap_or_else(|_| "Unknown error".to_string());
        let error_msg = format!("Groq API error {}: {}", status, error_text);
        let _ = app.emit("llm-error", ErrorPayload { error: error_msg.clone() });
        return Err(error_msg);
    }

    let mut stream = response.bytes_stream();
    let mut accumulated_text = String::new();

    while let Some(item) = stream.next().await {
        let chunk = item.map_err(|e| {
            let error_msg = format!("Stream error: {}", e);
            let _ = app.emit("llm-error", ErrorPayload { error: error_msg.clone() });
            error_msg
        })?;

        let chunk_str = String::from_utf8_lossy(&chunk);

        for line in chunk_str.lines() {
            if line.starts_with("data: ") {
                let data = &line[6..];

                if data == "[DONE]" {
                    break;
                }

                if let Ok(response) = serde_json::from_str::<ChatStreamResponse>(data) {
                    if let Some(choice) = response.choices.first() {
                        if let Some(content) = &choice.delta.content {
                            accumulated_text.push_str(content);

                            let _ = app.emit(
                                "llm-streaming",
                                StreamingPayload {
                                    chunk: content.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    // Clean and parse the response (using existing JSON repair logic)
    println!("📥 Raw LLM response (first 200 chars): {}", &accumulated_text[..accumulated_text.len().min(200)]);

    let cleaned_text = clean_json_response(&accumulated_text);

    let result: OptimizationResult = serde_json::from_str(&cleaned_text).map_err(|e| {
        eprintln!("❌ JSON Parse Error: {}", e);
        eprintln!("📄 Full cleaned response:\n{}", cleaned_text);
        eprintln!("📄 Original response:\n{}", accumulated_text);

        let error_msg = format!(
            "Failed to parse JSON response: {}\n\nCleaned response:\n{}\n\nPlease try again.",
            e,
            &cleaned_text[..cleaned_text.len().min(500)]
        );
        let _ = app.emit("llm-error", ErrorPayload { error: error_msg.clone() });
        error_msg
    })?;

    println!("✅ Successfully parsed JSON response");

    Ok(result)
}

// Helper: Clean JSON response (existing logic from original optimize_text)
fn clean_json_response(accumulated_text: &str) -> String {
    let mut cleaned_text = accumulated_text
        .trim()
        .strip_prefix("```json")
        .or_else(|| accumulated_text.trim().strip_prefix("```"))
        .unwrap_or(accumulated_text.trim())
        .strip_suffix("```")
        .unwrap_or(accumulated_text.trim())
        .trim()
        .to_string();

    println!("🔧 Attempting JSON repair...");

    // Fix: Missing opening brace AND quote
    if cleaned_text.starts_with("optimized\"") {
        cleaned_text = format!("{{\"{}",  &cleaned_text[9..]);
        println!("🔧 Added missing opening brace and quote");
    } else if cleaned_text.starts_with("\"optimized\"") {
        cleaned_text = format!("{{{}", cleaned_text);
        println!("🔧 Added missing opening brace");
    }

    // Fix: LLM typo - "ration" -> "rationale"
    cleaned_text = cleaned_text.replace("\"ration\":", "\"rationale\":");

    // Fix: ,rationale" -> ,"rationale"
    cleaned_text = cleaned_text.replace(",rationale\"", ",\"rationale\"");
    cleaned_text = cleaned_text.replace(",optimized\"", ",\"optimized\"");

    // Fix: "rationale "value -> "rationale": "value (missing colon - space before closing quote)
    cleaned_text = cleaned_text.replace("\"rationale \"", "\"rationale\": \"");
    cleaned_text = cleaned_text.replace("\"optimized \"", "\"optimized\": \"");

    // Fix: "rationale":Value -> "rationale":"Value" (missing quotes around value)
    if cleaned_text.contains("\"rationale\":") && !cleaned_text.contains("\"rationale\":\"") {
        if let Some(pos) = cleaned_text.find("\"rationale\":") {
            let after_colon = pos + "\"rationale\":".len();
            // Skip whitespace
            let mut actual_start = after_colon;
            while cleaned_text.chars().nth(actual_start) == Some(' ') {
                actual_start += 1;
            }
            if cleaned_text.chars().nth(actual_start) != Some('"') {
                // Insert quote after whitespace
                cleaned_text.insert(actual_start, '"');
                // Find the closing brace and insert quote before it
                if let Some(end_pos) = cleaned_text[actual_start..].find('}') {
                    cleaned_text.insert(actual_start + end_pos, '"');
                }
                println!("🔧 Added missing quotes around rationale value");
            }
        }
    }

    // Fix: "rationale":" "value (extra quote after colon)
    cleaned_text = cleaned_text.replace("\":\" \"", "\": \"");

    // Fix: value"" -> value" (double quotes at end)
    cleaned_text = cleaned_text.replace("\"\"}", "\"}");
    cleaned_text = cleaned_text.replace("\"\",", "\",");

    println!("🧹 Cleaned text: {}", &cleaned_text[..cleaned_text.len().min(200)]);

    cleaned_text
}
