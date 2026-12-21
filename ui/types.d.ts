// Data shared by the embedded WebView and the isolated browser preview.
type Scalar = boolean | number
type StartupMode = 'off' | 'ui' | 'background'
interface Appearance {
  theme:'system'|'light'|'dark'
  colors:'vrcq'|'neon'|'classic'|'catppuccin'|'everforest'|'gruvbox'|'kanagawa'|'rose-pine'|'solarized'|'tokyo-night'|'mono'|'high-contrast'
  accent:'' | `#${string}`
  style:'default'|'sharp'|'round'
  effects:'none'|'liquid-glass'|'glass'|'mica'|'transparent'|'wave'|'crt'
}
type Locale = 'ja' | 'en'
interface Bridge {
  postMessage(body: string): void
}
interface Reply<T = unknown> {
  data?: T
  error?: string
}
interface Window {
  ipc?: Bridge
  vrcqPreview?: Bridge
  receive(id: number, result: Reply): void
}
interface PanelControl {
  label: string
  kind: 'hold' | 'toggle' | 'int' | 'float'
  address: string
  min: number
  max: number
  key: string
}
interface Binding {
  label: string
  key: string
  value: number
  modified?: number
}
interface ActiveControl {
  source: string
  control: PanelControl
  bindings?: { modifier: Binding; pulses: Binding[]; rest: number }
  armed: boolean
  longrun: boolean
}
interface Preferences {
  locale: Locale | ''
  input: boolean
  osc: boolean
  mcp: boolean
  hotReload: boolean
  appearance: Appearance
  presets: boolean
  port: number
  mcpPort: number
  library: { mode: string; manifest: {name: string; avatar: string; requires: string[]; controls: PanelControl[]} }[]
}
type SettingKey = { [K in keyof Preferences]: Preferences[K] extends boolean ? K : never }[keyof Preferences]
interface CameraControl {
  tool: string
  schema: {type: 'boolean' | 'number' | 'integer'; minimum?: number; maximum?: number} | null
  value: Scalar | null
}
interface Timeline {
  photo_seconds: number | null
  busy: boolean
  id: string | null
  phase: string
  generation: number | null
  camera: boolean
  duration_ms: number | null
  recording: 'none' | 'dolly' | null
  events: number | null
  elapsed_ms: number | null
  start_at: string | null
  error: string
}
interface PreviewReply {
  image?: string
}
interface UiState {
  config: Preferences
  generation: number
  active: ActiveControl[]
  connected: boolean
  paused: boolean
  avatar: string
  params: Record<string, Scalar>
  held: string[]
  floats: string[]
  axes: string[]
  buttons: string[]
  trackers: string[]
  eyes: [string,string[]][]
  eyeHeight: {metres:number|null; min:number|null; max:number|null}
  longrunEnabled: boolean
  camera?: Record<string, CameraControl>
  timeline: Timeline
  window?: {pinned: boolean; maximized: boolean; backdrop?: boolean}
  hotReload: {status: string; code?: string; version?: number; linked?: boolean; transient?: boolean}
  simulation: boolean
  startupModes: Record<'unity'|'vrchat', StartupMode>
  unity: string[]
  presets: {name: string; active: boolean}[]
  mcpError: string
  mcpRunning: boolean
  mcpToolCount: number
  errors: string[]
  conflicts: string[]
  remote: number
  receive: number
  rx: number
  tx: number
  queryRequests?: number
  queryTrees?: number
  log: [string,string,unknown[]][] | null
}
