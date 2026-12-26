// Shared type definitions for GenHub

export interface Provider {
  id: string; name: string; base_url: string;
  api_key: string | null; icon: string;
  category: string; enabled: boolean; sort_order: number;
}

export interface CliTool {
  id: string; name: string; config_type: string;
  config_path: string; active_provider_id: string | null;
  enabled: boolean; description: string;
}

export interface ModelCapability {
  id: string;
  name?: string;
  function_calling: boolean | null;
  context_window?: number;
  input_modalities?: string[];
  output_modalities?: string[];
}

export interface ToolDetectResult {
  tool_id: string; tool_name: string; icon: string;
  installed: boolean; config_dir: string; command: string;
}
