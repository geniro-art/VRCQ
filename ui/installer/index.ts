(() => {
  type Stage = 'list' | 'ready' | 'download' | 'prepare' | 'install' | 'complete'
  const versions = document.querySelector<HTMLSelectElement>('#versions')!
  const language = document.querySelector<HTMLSelectElement>('#language')!
  const install = document.querySelector<HTMLButtonElement>('#install')!
  const change = document.querySelector<HTMLButtonElement>('#change')!
  const steps = document.querySelectorAll('#steps li')
  const status = document.querySelector('#status')!
  const mark = document.querySelector('#mark')!
  const edge = document.querySelector<SVGPathElement>('#edge')!
  const amount = document.querySelector('#amount')!
  const licenses = document.querySelector<HTMLButtonElement>('#licenses')!
  const notices = document.querySelector('#notices')!.textContent!
  const dialog = document.querySelector('dialog')!
  const text = (selector:string, value:string) => { document.querySelector(selector)!.textContent = value }
  const send = (request:object) => window.ipc?.postMessage(JSON.stringify(request))
  for (const [code, name] of Object.entries(languages)) {
    const option = new Option(name, code)
    option.lang = code
    language.add(option)
  }
  language.value = systemLocale()
  const t = (ja:string, en:keyof typeof installerPhrases, ...values:string[]) =>
    translate(language.value as Locale, ja, en, installerPhrases[en], values)
  let catalog: InstallerCatalog | undefined
  let target = ''
  let folder = ''
  let stage: Stage = 'ready'
  let error = ''
  let confirmed = false
  let picked = false
  let removing: InstallerRemoval | undefined

  // The packaged file contains all notices. Inflate them only when requested.
  licenses.hidden = !notices
  licenses.onclick = async () => {
    const content = dialog.querySelector('#terms')!
    dialog.showModal()
    content.scrollTop = 0
    if (content.textContent) return
    try {
      const bytes = Uint8Array.from(atob(notices), c => c.charCodeAt(0))
      const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))
      const [mit, thirdParty]:[string,string] = await new Response(stream).json()
      for (const paragraph of mit.trim().split(/\n\n+/)) {
        const p = document.createElement('p')
        p.textContent = paragraph
        content.append(p)
      }
      const pre = document.createElement('pre')
      pre.textContent = thirdParty
      content.append(pre)
    } catch {
      content.textContent = t('ライセンスを表示できませんでした。','Unable to display licenses.')
    }
  }

  function older() {
    if (!catalog?.installed || !target) return false
    const current = catalog.installed.split('.').map(Number)
    const next = target.split('.').map(Number)
    const i = next.findIndex((v, i) => v !== current[i])
    return i !== -1 && next[i] < current[i]
  }

  // Keep existing option nodes while a menu is open and the same list comes back.
  function options() {
    const tags = catalog?.versions ?? []
    const labels = target ? tags : ['', ...tags]
    const placeholder = stage === 'list' ? t('取得中…','Loading…') : t('バージョンを選択','Choose version')
    for (const [i, v] of labels.entries()) {
      const latest = !!v && v === tags[0] ? t('最新版','Latest') : ''
      const label = v ? 'v' + v : placeholder
      const old = versions.options[i]
      if (old?.value === v && old.textContent === label + latest) continue
      const option = new Option(label, v)
      if (latest) {
        const badge = document.createElement('span')
        badge.className = 'latest'
        badge.textContent = latest
        option.append(badge)
      }
      if (!v) option.disabled = true
      if (old) old.replaceWith(option)
      else versions.add(option)
    }
    versions.options.length = labels.length
    versions.value = target
  }

  function location() {
    const movable = !!catalog?.movable.includes(target)
    const path = removing?.folder || catalog?.current || (movable && folder) || catalog?.standard || ''
    const label = document.querySelector<HTMLElement>('#folder')!
    text('#folder bdi',path)
    label.title = path ? t('インストール先','Install location') + ': ' + path : ''
    change.textContent = t('変更','Change')
    change.setAttribute('aria-label',t('インストール先を変更','Change install location'))
    change.hidden = !!removing || !catalog || !!catalog.current
    change.disabled = stage !== 'ready' || !movable
    change.title = target && !movable ? t('このバージョンの保存先は変更できません','This version cannot be installed elsewhere') : ''
  }

  function hint() {
    const errors: Record<string,string> = {
      network:t('ダウンロードできません。接続を確認して再試行してください。','Download failed. Check your connection and retry.'),
      changed:t('配布ファイルが変わりました。バージョンを選び直してください。','The release changed. Choose the version again.'),
      write:t('保存できません。空き容量と書き込み権限を確認してください。','Could not save setup. Check free space and permissions.'),
      running:t('VRCQ を終了できませんでした。手動で閉じて再試行してください。','Could not close VRCQ. Close it yourself and try again.'),
      settings:t('設定を移行できません。%LOCALAPPDATA%\\VRCQ の設定ファイルと書き込み権限を確認してください。','Could not migrate settings. Check the files and write permissions in %LOCALAPPDATA%\\VRCQ.'),
      folder:t('このフォルダーには書き込めません。別の場所を選んでください。','Cannot write to this folder. Choose another location.'),
      start:t('セットアップを起動できませんでした。','Could not start setup.'),
      install:t('インストールを確認できませんでした。再試行してください。','Could not confirm installation. Please try again.'),
      language:t('言語を保存できませんでした。起動後に「設定 → 一般」で変更できます。','Language was left unchanged. Set it in Settings → General after launch.'),
      used:t('VRCQ が使用中です。VRCQ と接続中の MCP クライアントを閉じて再試行してください。','VRCQ is in use. Close it and any connected MCP client, then retry.'),
      remove:t('アンインストーラーを起動できませんでした。','Could not start the uninstaller.'),
      open:t('スタートメニューから VRCQ を起動してください。','Open VRCQ from the Start menu.')
    }
    if (error) return errors[error] || errors.install
    if (removing) {
      if (stage === 'complete') return t('設定と操作プロファイルはこの PC に残しています。','Your settings and control profiles are still on this PC.')
      if (stage === 'list') return t('VRCQ を閉じて削除しています…','Closing and removing VRCQ…')
      return t('自動起動も解除します。設定と操作プロファイルは残ります。','This also turns off automatic startup. Settings and control profiles stay.')
    }
    if (stage === 'list') return t('公開中のバージョンを確認しています…','Checking available versions…')
    if (stage === 'complete') return t('次回からはスタートメニューで VRCQ を開けます。','You can now open VRCQ from the Start menu.')
    if (stage === 'install') return t('インストールが終わるまでお待ちください。','Please wait for installation to finish.')
    if (stage === 'prepare') return t('インストールの準備をしています。','Preparing the installation.')
    if (stage === 'download') return t('GitHub から選んだバージョンを取得しています。','Fetching the selected release from GitHub.')
    if (older()) return t('古い版に戻します。先に設定をバックアップしてください。','This replaces a newer version. Back up your settings first.')
    if (!catalog?.online) return t('接続を確認してバージョン欄をもう一度開いてください。','Check your connection and reopen the version menu.')
    if (!catalog.versions.length) return t('インストールできる正式版がありません。','No stable releases are available.')
    if (!target) return t('バージョンを選び直してください。','Please select a version again.')
    return ''
  }

  function render() {
    const active = stage !== 'ready' && stage !== 'list'
    const done = stage === 'complete'
    const tag = target ? 'v' + target : ''
    document.documentElement.lang = language.value
    if (stage === 'ready') delete document.body.dataset.stage
    else document.body.dataset.stage = stage
    text('#about',t('VRChat Inc. とは無関係の非公式ツールです。',
      'Unofficial tool. No affiliation with VRChat Inc.'))
    text('#licenses span',t('ライセンス:','License:'))
    text('#license-title',t('ライセンス','Licenses'))
    document.querySelector('#close')!.setAttribute('aria-label',t('閉じる','Close'))
    if (removing) {
      const busy = stage === 'list'
      text('h1', done ? t('アンインストール完了','VRCQ was removed') : busy ? t('アンインストール中','Removing VRCQ') : t('VRCQ をアンインストール','Uninstall VRCQ'))
      text('#summary', removing.version ? 'VRCQ v' + removing.version : 'Windows x64')
      location()
      status.classList.toggle('warn', !!error)
      status.textContent = hint()
      install.disabled = busy
      text('#install span', done ? t('閉じる','Close') : busy ? t('処理中…','Working…') : t('アンインストール','Uninstall'))
      return
    }
    const title = done ? t('インストール完了', 'Installation complete') :
      active ? t('インストール中', 'Installing VRCQ') : t('VRCQ セットアップ', 'VRCQ Setup')
    text('h1', title)
    const subtitle = ['Windows x64']
    if (active) subtitle.unshift('VRCQ ' + tag)
    else if (catalog?.installed) subtitle.push(t('インストール済み', 'Installed') + '  v' + catalog.installed)
    text('#summary', subtitle.join('   ·   '))
    document.querySelector<HTMLElement>('#options')!.hidden = active
    document.querySelector<HTMLElement>('#steps')!.hidden = !active
    if (!active) {
      text('label[for=versions]', t('バージョン','Version'))
      text('label[for=language]', t('表示言語','Language'))
      versions.setAttribute('aria-busy',String(stage === 'list'))
      options()
      location()
    } else {
      const labels = [t('ダウンロード','Download release'),t('ファイルを準備','Prepare files'),t('インストール','Install VRCQ')]
      const current = ['download','prepare','install','complete'].indexOf(stage)
      steps.forEach((step,i) => {
        step.className = i < current ? 'past' : i === current ? 'current' : ''
        step.querySelector('span')!.textContent = labels[i]
      })
    }
    status.classList.toggle('warn', !!error || (stage === 'ready' && (older() || !catalog?.versions.length)))
    status.textContent = hint()
    install.disabled = !done && (stage !== 'ready' || !target)
    let action = tag ? t('{0} をインストール','Install {0}',tag) : t('インストール','Install')
    if (tag && target === catalog?.installed) action = t('{0} を再インストール','Reinstall {0}',tag)
    if (older()) action = confirmed ? t('確認して {0} をインストール','Confirm downgrade to {0}',tag) :
      t('{0} に戻す','Downgrade to {0}',tag)
    text('#install span', done ? t('VRCQ を開く','Open VRCQ') : active ? t('処理中…','Working…') : action)
  }

  // Reserve the end of the outline for staging and installing the downloaded file.
  function progress(value:number) {
    edge.style.strokeDashoffset = String(100 - value)
    mark.setAttribute('role','progressbar')
    mark.setAttribute('aria-label', t('インストールの進捗','Installation progress'))
    mark.setAttribute('aria-valuenow', String(Math.round(value)))
    mark.removeAttribute('aria-hidden')
  }
  function load() {
    if (stage !== 'ready') return
    stage = 'list'
    confirmed = false
    error = ''
    render()
    send({action:'list'})
  }
  function saved(locale:string) {
    if (isLocale(locale)) language.value = locale
  }
  window.catalog = data => {
    if (target && !data.versions.includes(target)) target = ''
    else if (!target && !catalog?.versions.length) target = data.versions[0] || ''
    // Reinstalling must not change the saved language unless the user picks one.
    if (!catalog && !picked) saved(data.language)
    catalog = data
    stage = 'ready'
    render()
  }
  window.chosen = path => {
    folder = path
    error = ''
    render()
  }
  window.downloaded = (bytes,total) => {
    const kb = (n:number) => Math.ceil(n / 1024).toLocaleString(language.value)
    amount.textContent = kb(bytes) + ' / ' + kb(total) + ' KiB'
    progress(6 + 56 * Math.min(1,bytes / total))
  }
  window.preparing = () => { stage = 'prepare'; progress(68); render() }
  window.installing = () => { stage = 'install'; progress(82); render() }
  window.complete = saved => { stage = 'complete'; error = saved ? '' : 'language'; progress(100); render() }
  function remove() {
    stage = 'list'
    error = ''
    render()
    send({action:'uninstall'})
  }
  window.removal = data => {
    removing = data
    document.body.dataset.mode = 'remove'
    saved(data.language)
    stage = 'ready'
    if (data.start) remove()
    else render()
  }
  window.removed = () => { stage = 'complete'; error = ''; render() }
  window.failed = code => {
    error = code
    if (stage !== 'complete') {
      stage = 'ready'
      edge.style.strokeDashoffset = '100'
      mark.setAttribute('aria-hidden', 'true')
    }
    confirmed = false
    render()
  }
  // Refresh once per interaction, including direct changes from accessibility tools.
  let checkedOnOpen = false
  function openMenu() {
    checkedOnOpen = true
    load()
  }
  versions.onpointerdown = e => { if (e.button === 0 && e.target === versions) openMenu() }
  versions.onkeydown = e => {
    if (e.key === 'Escape') checkedOnOpen = false
    if (!e.repeat && !checkedOnOpen && ['Enter',' ','ArrowUp','ArrowDown','F4'].includes(e.key)) openMenu()
  }
  versions.onblur = () => { checkedOnOpen = false }
  versions.onchange = () => {
    target = versions.value
    confirmed = false
    error = ''
    if (!checkedOnOpen && stage === 'ready') load()
    else render()
    checkedOnOpen = false
  }
  language.onchange = () => { picked = true; render() }
  change.onclick = () => send({action:'browse'})
  install.onclick = () => {
    if (removing) {
      if (stage === 'complete') send({action:'close'})
      else if (stage === 'ready') remove()
      return
    }
    if (stage === 'complete') { send({action:'open'}); return }
    if (stage !== 'ready' || !target) return
    if (older() && !confirmed) {
      confirmed = true
      error = ''
      render()
      return
    }
    stage = 'download'
    error = ''
    amount.textContent = ''
    progress(6)
    render()
    send({action:'install',version:target,language:language.value})
  }
  load()
})()
