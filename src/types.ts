// Windows UI Automation types

export interface Rect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface FocusedField {
  text: string;
  bounds: Rect;
  element_type: string; // "Edit" | "Document"
}
