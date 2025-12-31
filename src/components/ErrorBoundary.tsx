import React, { Component, ReactNode } from "react";

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
  error: Error | null;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  constructor(props: ErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false, error: null };
  }

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { hasError: true, error };
  }

  componentDidCatch(error: Error, errorInfo: React.ErrorInfo) {
    console.error("Error Boundary caught an error:", error, errorInfo);
  }

  handleReset = () => {
    this.setState({ hasError: false, error: null });
  };

  render() {
    if (this.state.hasError) {
      return (
        <div style={{
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          justifyContent: "center",
          minHeight: "100vh",
          padding: "20px",
          backgroundColor: "#f9fafb",
        }}>
          <div style={{
            backgroundColor: "white",
            borderRadius: "12px",
            padding: "40px",
            maxWidth: "600px",
            boxShadow: "0 10px 40px rgba(0, 0, 0, 0.1)",
          }}>
            <h1 style={{
              color: "#dc2626",
              marginBottom: "20px",
              fontSize: "24px",
              fontWeight: "600",
            }}>
              ⚠️ Something went wrong
            </h1>
            <p style={{
              color: "#6b7280",
              marginBottom: "20px",
              fontSize: "16px",
              lineHeight: "1.6",
            }}>
              The application encountered an unexpected error. This has been logged for debugging.
            </p>
            {this.state.error && (
              <pre style={{
                backgroundColor: "#f3f4f6",
                padding: "15px",
                borderRadius: "6px",
                fontSize: "14px",
                color: "#374151",
                overflow: "auto",
                marginBottom: "20px",
              }}>
                {this.state.error.toString()}
              </pre>
            )}
            <button
              onClick={this.handleReset}
              style={{
                backgroundColor: "#dc2626",
                color: "white",
                border: "none",
                padding: "12px 24px",
                fontSize: "16px",
                fontWeight: "600",
                borderRadius: "6px",
                cursor: "pointer",
                transition: "background-color 0.2s ease",
              }}
              onMouseOver={(e) => e.currentTarget.style.backgroundColor = "#b91c1c"}
              onMouseOut={(e) => e.currentTarget.style.backgroundColor = "#dc2626"}
            >
              Try Again
            </button>
          </div>
        </div>
      );
    }

    return this.props.children;
  }
}
