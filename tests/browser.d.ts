// Globals available to Playwright callbacks inside the app's WebView.
declare const state: UiState
declare const snapshot: UiState
declare function shapeKeyView():string
declare const bridge: Bridge
declare const busy: boolean
declare const tab: string
declare const edits: Map<string, unknown>
declare const preview: unknown
declare const profileDraft: object
declare function rpc(op:'state',data?:object):Promise<UiState>
declare function rpc(op:'posePreview',data:{info:true}|{edit:PoseFrame}):Promise<PoseView>
declare function rpc(op:'poseClip',data:{name:string}):Promise<object>
declare function rpc(op:'posePlay',data:object):Promise<PoseOutput>
declare function rpc(op:'direct',data:{name:string;value:number[];generation:number}):Promise<unknown>
declare function rpc(op:'pause',data:{value:boolean}):Promise<unknown>
declare function rpc(op:'appearance',data:{key:string;value:string}):Promise<unknown>
declare function rpc(op:'sidebar',data:{value:object}):Promise<unknown>
declare function rpc(op:'camera',data:{name:string;args:object}):Promise<unknown>
declare function poll(): Promise<void>
declare namespace PoseEditor {function restyle(): void}
declare namespace Pose3D {
  function look():unknown
  function figure(kind:PoseFigure,rig:PoseFrame,look:unknown):unknown
  function posed(model:unknown,view:PoseView):PoseBones
}
interface Window {frames3d?: number}
declare function paintQuickActions(): void
declare function paintHeightReset(): void
declare function paintPreview(): void
declare function closePreview(): void
declare function $(selector: string): HTMLElement
interface Window {
  exchange(message: unknown): Promise<Reply>
  beforeStyleEdit?: boolean
  newScript?: boolean
}
declare function go(tab: string): void
