// Data shared by the embedded WebView and the isolated browser preview.
type Scalar = boolean | number
type StartupMode = 'off' | 'ui' | 'background'
interface Appearance {
  theme:'system'|'light'|'dark'
  palette:'vrcq'|'neon'|'classic'|'catppuccin'|'everforest'|'gruvbox'|'kanagawa'|'rose-pine'|'solarized'|'tokyo-night'|'mono'|'high-contrast'
  accent:'' | 'gaming' | `#${string}`
  style:'default'|'sharp'|'round'
  effects:'none'|'liquid-glass'|'glass'|'mica'|'transparent'|'wave'|'crt'
}
type Locale = 'ja' | 'en' | 'ko' | 'zh' | 'es' | 'pt'
interface Bridge {
  postMessage(body: string): void
}
interface Reply<T = unknown> {
  data?: T
  error?: string
}
interface Window {
  ipc?: Bridge
  /** The only page of this window. The main window has none. */
  vrcqPage?: string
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
  profile: string
}
interface LaunchProfile {
  id: number
  name: string
  desktop: boolean
}
type PoseFigure='doll'|'sticks'
interface Preferences {
  locale: Locale | ''
  focusKey: string
  input: boolean
  osc: boolean
  activeProfile: number
  launchProfiles: LaunchProfile[]
  streamOutput: boolean
  pauseGimmicksWithCamera: boolean
  cameraPreview: {edge:number;fps:number}
  cameraHandles: {move:number;aim:number;lift:number}
  statusPresets: {status:string;message:string}[]
  poseFigure: PoseFigure
  poseHidden: string[]
  poseKeys: {clip:string;key:string;taps:number;times?:number}[]
  sidebar: {collapsed:boolean;width:number;folded:string[];widths:Record<string,number>}
  /** Pages open in windows of their own. */
  pageWindows: string[]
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
  default: number | null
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
  width?: number
  height?: number
  previewWidth?: number
  previewHeight?: number
}
interface ExpressionItem {
  label:string
  kind:'QuickActions'|'SubMenu'|'Toggle'|'Button'|'RadialPuppet'|'TwoAxisPuppet'|'FourAxisPuppet'|'ShapeKey'
  enabled:boolean
  on:boolean
  open:boolean
  branch:boolean
  children:number|null
  icon:number|null
  labels:string[]
  axes:{axis:number;min:number;integer:boolean;enabled:boolean;value:number|null;initial:number|null}[]
}
interface ShapeKey {
  label:string
  global:boolean
  enabled:boolean
  initial:number
  value:number|null
}
/** An object of the avatar to turn on and off. Parents come before their children. */
interface AvatarObject {
  label:string
  depth:number
  global:boolean
  enabled:boolean
  on:boolean
}
interface ExpressionMenu {
  revision:number
  levels:ExpressionItem[][]
  icons?:Record<number,string>
}
interface CloudAvatar {
  id:string
  name:string|null
  author:string|null
  public:boolean
  image:string|null
  platforms:string[]
  rating:string|null
}
interface CloudFriend {
  id:string
  name:string|null
  status:string|null
  message:string|null
  image:string|null
  // Empty for private worlds. Then place says why.
  location:string
  place:string
}
interface CloudNotification {
  id:string
  type:string|null
  user:string|null
  name:string|null
  message:string|null
  at:string|null
  location:string|null
  world:string|null
}
interface CloudWorld {
  id:string
  name:string|null
  author:string|null
  image:string|null
  occupants:number|null
}
interface CloudLists {
  // null until the first reply from VRChat
  mine?:CloudAvatar[]|null
  favorites?:CloudAvatar[]|null
  me?:{id:string;name:string;status:string;message:string|null;location:string;bio?:string|null;pronouns?:string|null;image?:string|null
    avatarName?:string|null;trust?:string;plus?:boolean;adult?:boolean;languages?:string[]
    joined?:string|null;login?:string|null;platform?:string|null
    friends?:number|null;online?:number|null;active?:number|null
    badges?:string[];pastNames?:string[];links?:string[];history?:string[]}|null
  friends?:CloudFriend[]|null
  notifications?:CloudNotification[]|null
  recent?:CloudWorld[]|null
  saved?:CloudWorld[]|null
}
interface CloudState {
  count:number
  revision:number
  page?:string
  error?:string|null
  acting?:boolean
  loading?:boolean
  outcome?:{number:number;action:string;error:string|null}|null
  // Absent when the panel already shows this revision.
  lists?:CloudLists
  worlds?:Record<string,string>
}
interface UiState {
  pose:PoseOutput
  config: Preferences
  generation: number
  active: ActiveControl[]
  connected: boolean
  sourceProfile: number
  connectedProfiles: number[]
  runningProfiles?: number[]
  startingProfiles?: number[]
  loadingProfiles?: number[]
  windowSlot?: number
  // False for the portable edition. Absent in the preview.
  installed?: boolean
  // True for the MSIX editions, which Windows updates and removes.
  packaged?: boolean
  paused: boolean
  avatar: string
  params: Record<string, Scalar>
  held: string[]
  gaze: boolean
  /** Values of the active controls when the avatar loaded. */
  initial: (number | null)[]
  floats: string[]
  hasExpressions: boolean
  expressionMenu?: ExpressionMenu
  shapeKeys?: {mesh:string;keys:ShapeKey[]}[]
  objects?: AvatarObject[]
  axes: string[]
  buttons: string[]
  trackers: string[]
  eyes: [string,string[]][]
  eyeHeight: {metres:number|null; min:number|null; max:number|null; adjustable:boolean; defaultMetres:number|null}
  disabledProfiles: string[]
  cameraOpen: boolean
  /** Camera X, Y, Z, pitch, yaw and roll. Null until VRChat reports them. */
  viewpoint: [number,number,number,number,number,number]|null
  gimmicksPausedByCamera: boolean
  micMuted: boolean|null
  afk: boolean|null
  camera?: Record<string, CameraControl>
  timeline: Timeline
  window?: {pinned: boolean; maximized: boolean; backdrop?: boolean; focusBlocked?: boolean}
  cloud?: CloudState | null
  hotReload: {status: string; profiles?: number[]; signingIn?: boolean; qrWait?: number; code?: string | null; qr?: {size: number; path: string} | null; version?: number; linked?: boolean; transient?: boolean}
  simulation: boolean
  startupModes: Record<'unity'|'vrchat', StartupMode>
  unity: string[]
  presets: {name: string; active: boolean}[]
  mcpError: string
  mcpRunning: boolean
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

type XYZ=[number,number,number]
type Rotation=[number,number,number,number]
type PoseFrame=Record<string,XYZ>
type PoseBone={p:XYZ;q:Rotation}
type PoseBones=Record<string,PoseBone>
interface PoseView {
  frame:PoseFrame
  bones:PoseBones
  rig?:PoseFrame
  rigRevision?:number
  parts?:{id:string;min:XYZ;max:XYZ}[]
}
type PoseMode='trackers'|'avatar'|'emote'
interface PoseOutput {
  name:string|null
  id:string|null
  eyeHeight:number|null
  scale:number
  calibrated:boolean
  rigRevision:number
  mode:PoseMode|null
  session:number|null
  clip:string|null
  position:number|null
  remote:boolean
  trackers:boolean
  avatar:boolean
  shared:boolean
  emote:boolean
  /** A standard emote reported by VRChat outside the current session. */
  externalEmote:number|null
  shift:[number,number,number]
  maxShift:number
  /** What the avatar was built to receive: body, head, arms, legs, toes, fingers. */
  parts:string[]
  /** The parts of these that only the wearer sees, on an avatar that shares others. */
  hidden:string[]
  /** Whether others see every finger joint, and not only the curl. */
  joints:boolean
  view:boolean
}
