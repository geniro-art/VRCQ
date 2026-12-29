// Inputs for VR mode. The hand menus stand here too, one for each hand.
const VR_BUTTONS=['ComfortLeft','ComfortRight','GrabLeft','GrabRight','UseLeft','UseRight','DropLeft','DropRight','ToggleSitStand']
function vrView(){
 const side=(key:'Left'|'Right')=>{
   const left=key==='Left'
   const title=left?t('左','Left'):t('右','Right')
   const hand=(action:string,label:string)=>
     action==='Grab'?latchButton(action+key,title):holdButton(action+key,label,'','',title)
   return `<section class="input-side">
     <h3>${title}</h3>
     ${holdButton('Comfort'+key,left?t('左にスナップ','Snap left'):t('右にスナップ','Snap right'))}
     ${holdButton('QuickMenuToggle'+key,t('メニュー','Menu'),'','',title)}
     ${hand('Grab',t('つかむ','Grab'))}
     ${hand('Use',t('使う','Use'))}
   </section>`
 }
 return `<section class="panel" data-fold="hands">${foldTitle('hands',t('手・姿勢','Hands & posture'))}<div class="input-pad vr-pad">
   ${side('Left')}
   <section class="input-motion">
     <h3>${t('姿勢','Posture')}</h3>
     ${holdButton('ToggleSitStand',t('座位・立位','Sit / stand'))}
   </section>
   ${side('Right')}
 </div></section>
 <div class="input-options vr-options">${inputColumns(['trackers'])}</div>`
}
