// The browser preview has its own frame. Only the Windows host sends window state.
let titlebarKey=''
function paintTitlebar(){
 if(!state.window)return
 const {pinned,maximized}=state.window
 if(ownPage)$('#pageTitle').textContent=pageTitle(ownPage)??''
 const key=[lang,pinned,maximized].join()
 if(key===titlebarKey)return
 titlebarKey=key
 const bar=$('#titlebar')
 bar.hidden=false
 bar.toggleAttribute('data-maximized',maximized)
 function label(action:string,name:string){
   const b=bar.querySelector<HTMLButtonElement>(`[data-action="window:${action}"]`)!
   b.title=name
   b.setAttribute('aria-label',name)
   return b
 }
 const pin=label('pin',t('常に前面に表示','Always on top'))
 pin.setAttribute('aria-pressed',String(pinned))
 if(pinned)pin.title=t('前面固定を解除','Turn off always on top')
 label('minimize',t('最小化','Minimize'))
 label('maximize',maximized?t('元に戻す','Restore'):t('最大化','Maximize'))
 label('close',t('閉じる','Close'))
}
$('#window-edges').onpointerdown=e=>{
 const action=(e.target as HTMLElement).dataset.resize
 if(!action||e.button!==0||!e.isPrimary||!state?.window||state.window.maximized)return
 e.preventDefault()
 rpc('window',{action}).catch(fail)
}
// Older WebView2 runtimes pass title-bar clicks through instead of handling app-region.
for(const bar of [$('#titlebar'),$('#sidebar-head')])bar.onmousedown=e=>{
 if(!state?.window)return
 if(e.target instanceof Element&&e.target.closest('button'))return
 if(e.button===0){
   if(e.detail===2&&ownPage)refitWindow().catch(fail)
   else rpc('window',{action:e.detail===2?'maximize':'drag'}).catch(fail)
 }
}
