// YouTube reads chapters from the description. Group the short sidebar
// demonstrations and derive their timestamps from the same edit as the film.
import fs from 'node:fs'
import {fps,shots,total} from './promo-shots.mjs'

const topics=[
 ['open','VRCQ の画面とカメラ起動中の Expression Menu'],
 ['pose','腕のポーズと指の関節'],
 ['hair','Runtime ShapeKey・Object・専用ギミック「lastnote」'],
 ['wardrobe','着替え・ホットリロード・VR 操作'],
 ['chat','チャットとカメラ撮影'],
 ['user','プロフィール・フレンド・ワールド'],
 ['general','キー割り当て・外観・接続設定'],
 ['end','対応環境とクレジット']
]

export function uploadText(target){
 const starts=topics.map(([id])=>Math.floor(shots.find(s=>s.id===id).start/fps))
 const two=n=>String(n).padStart(2,'0')
 const chapters=topics.map(([,label],i)=>{
  const t=starts[i]
  if((i===0&&t!==0)||(starts[i+1]??total/fps)-t<10)throw Error('Review YouTube chapter '+label)
  return two(Math.floor(t/60))+':'+two(t%60)+' '+label
 })
 fs.writeFileSync(target+'/title.txt','VRChat向け便利ツール「VRCQ」｜アバター操作から撮影、フレンドの招待まで\n')
 fs.writeFileSync(target+'/description.txt',`VRCQ は、Windows で使える VRChat向け便利ツールです。
アバターの着替え、カメラ撮影、チャット、フレンドの招待、ワールド選びをひとつのサイドバーから操作できます。

動画で紹介する操作の例
・カメラを開いたまま Expression Menu で表情を切り替える
・Runtime ShapeKey のスライダーで前髪を調整する
・Object で帽子の表示をオン・オフする
・専用ギミック「lastnote」の「一輪」で手に花を咲かせる

体験デモ　https://vrcq.dev/#demo
使い方　https://vrcq.dev/guide/?lang=jpn
VRCQ for Unity　https://vrcq.dev/unity/

${chapters.join('\n')}

Expression Menu・ポーズ・Runtime ShapeKey・Object の操作には、VRCQ for Unity を使って設定したアバターが必要です。
服や小物は Runtime Object で選んでからビルドします。専用ギミックには対応するギミックの導入が必要です。
着替えやフレンド、ワールドの操作例にはデモ用のアカウント情報を使用しています。実際の利用には VRChat アカウントの連携が必要です。

撮影ワールド　Café Floréal（澤村さん）
アバター　Lapwing（©kuji）／ 販売元　久
https://kujishift.booth.pm/items/4993931
専用ギミック　lastnote（Unity で収録）
撮影・操作　VRChat、VRCQ、VRCQ for Unity

音楽・効果音（CC0 1.0）
Bright Side Street — WSOS
https://wsos.app/music/bright-side-street
Interface Sounds — Kenney
https://kenney.nl/assets/interface-sounds
Camera Shutter — phatcorns
https://freesound.org/people/phatcorns/sounds/250105/

VRCQ は VRChat Inc. とは無関係の非公式ツールです。
`)
}
