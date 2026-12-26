// This script runs before app.js in the browser preview only.
(() => {
  let version = '__VERSION__'
  let queue = Promise.resolve()
  let reported = false
  const restore = JSON.parse(sessionStorage.getItem('preview') || 'null')
  const showMock = location.hash === '#camera-mock'
  const initial = showMock ? 'camera' : location.hash.slice(1)
  // An embedded browser may already own a non-writable window.ipc.
  window.vrcqPreview = {
    postMessage(body) {
      const request = JSON.parse(body)
      if (request.id === 1) {
        if (restore) {
          tab = restore.tab
          filter = restore.filter
          sessionStorage.removeItem('preview')
        } else if (['deck','expressions','avatar','parameters','input','chat','updates','reload','camera','capture','lens','timeline','user','friends','worlds','vrchat','general','appearance','advanced'].includes(initial)) {
          tab = ['capture','lens','timeline'].includes(initial) ? 'camera' : initial
        }
        if (['input','chat'].includes(tab)) tab = 'avatar'
        if (['updates','reload'].includes(tab)) tab = 'general'
        // The initial poll was constructed before the URL or saved page was applied.
        if (request.op === 'state') {
          body = JSON.stringify({...request, camera:needsCameraState(tab), monitor:tab==='advanced', expressions:tab==='expressions'})
        }
      }
      // Keep presses and releases ordered like the WebView IPC queue.
      queue = queue.then(async () => {
        const response = await fetch('/ipc', {method:'POST', body})
        if (!response.ok) throw new Error('Preview IPC ' + response.status)
        window.receive(request.id, await response.json())
        if (request.id === 1 && !restore && initial === 'chat') {
          requestAnimationFrame(() => document.querySelector('.avatar-chat')?.scrollIntoView())
        }
        if (request.id === 1 && restore) requestAnimationFrame(() => {
          document.querySelector('main')!.scrollTop = restore.top
          const controls = document.getElementById('cameraControls')
          if (controls) controls.scrollTop = restore.controls ?? 0
        })
      }).catch(error => window.receive(request.id, {error:error.message}))
    }
  }

  async function watch() {
    try {
      const headers: Record<string,string> = {}
      if (!reported && document.querySelector('#content > *')?.getClientRects().length) {
        headers['X-VRCQ-Ready'] = (window.ipc ? 'webview' : 'browser') + ' / ' + tab
      }
      const response = await fetch('/watch/' + version, {headers})
      if (headers['X-VRCQ-Ready']) reported = true
      if (!response.ok || response.status === 204) return
      const update = await response.json()
      if (version.split('-')[0] !== update.version.split('-')[0]) {
        if (typeof tab === 'string') {
          const top = document.querySelector('main')!.scrollTop
          const controls = document.getElementById('cameraControls')?.scrollTop
          sessionStorage.setItem('preview', JSON.stringify({tab,filter,top,controls}))
        }
        location.reload()
      } else {
        document.querySelector('style')!.textContent = update.css
        version = update.version
      }
    } catch {
      // Retry while an editor saves files or the server restarts.
    } finally {
      setTimeout(watch, 400)
    }
  }
  watch()
})()
