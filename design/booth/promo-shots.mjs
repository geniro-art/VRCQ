// Cuts follow the beat of the recording. Round absolute time so the cuts don't drift.
export const fps=30, bpm=116
export const work='build/work/promo-live'
const at=beats=>Math.round(beats*60*fps/bpm)
const receiver='VRCQ for Unity 対応アバターで使用'
const account='VRChat アカウントの連携が必要です'
const avatar='アバター', settings='設定'

// page, duration in beats, sidebar label, action, condition, parent
const edit=[
 ['open',8],
 ['overview',4,avatar,'サイドバーから操作を選択'],
 ['faces',12,'Expression','メニューから表情を切り替え',receiver,avatar],
 ['height',10,'Expression','身長を調整して元の高さに戻す','Quick Actions　／　変更できる範囲はワールドにより異なります',avatar],
 ['pose',14,'ポーズ','手首をドラッグして腕の位置を調整',receiver,avatar],
 ['palm',14,'ポーズ','人差し指の関節を一つずつ調整','第1〜第3関節の曲げ具合と指の開きを指定',avatar],
 ['dance',8,'ポーズ','一覧からアニメーションを再生','VRChat の標準エモートと VRCQ のプリセット',avatar],
 ['hair',10,'ShapeKey','スライダーで前髪を隠して元に戻す','VRCQ for Unity で操作する項目を選択',avatar],
 ['objects',7,'Object','服や小物の表示を切り替え','VRCQ for Unity が必要です',avatar],
 ['deck',9,'専用ギミック','「一輪」をオンにして手に花を咲かせる','lastnote　／　Unity で撮影した映像と VRCQ の操作例',avatar],
 ['wardrobe',11,'着替え','一覧からアバターを切り替え','アカウント連携と OSC 接続が必要です',avatar],
 ['vr',7,'VR','右手でつかんで離す','VR モードで使用',avatar],
 ['parameters',8,'パラメータ','パラメーターを検索して操作を作成','',avatar],
 ['chat',10,'コミュニケーション','チャットを入力して送信','マイク、AFK、セーフモードの切り替えにも対応'],
 ['camera',16,'カメラ','カメラの位置を調整して撮影','Spout で VRChat のカメラ映像をプレビュー'],
 ['user',8,'ユーザー','ステータスメッセージを登録',account],
 ['friends',7,'フレンド','通知を確認してフレンドを招待',account],
 ['worlds',9,'ワールド','公開範囲を選んで部屋を作成',account],
 ['general',6,'一般','ギミックのキー割り当てを確認','',settings],
 ['appearance',13,'外観','配色・アクセント・スタイルを変更','',settings],
 ['advanced',6,'詳細設定','OSC の通信状況や設定方法を確認','',settings],
 ['connect',7,'接続','ゲームとアカウントの接続状況を確認'],
 ['end',6],
 ['credits',16]
]

// UI-only demonstrations. Each detail follows a captured state change, not a
// separate animation clock. Values are event index, label and CSS crop bounds.
const details={
 overview:[[0,'サイドバー',1,41,181,120]],
 objects:[[0,'Hat を非表示',190,53,280,121],[1,'Hat を表示',190,53,280,121],[2,'Hat を非表示',190,53,280,121]],
 wardrobe:[[0,'選択中のアバター',199,85,151,161],[1,'選択中のアバター',356,85,150,161],[3,'更新時の自動再読み込み',194,46,133,34]],
 vr:[[0,'右手',484,52,175,158]],
 parameters:[[0,'名前で検索',195,8,221,74],[8,'追加する項目',90,86,214,104]],
 user:[[0,'メッセージを入力',204,239,206,65],[9,'登録結果',204,346,164,64]],
 friends:[[0,'届いた招待',204,45,171,47],[1,'オンラインのフレンド',546,204,115,49],[2,'招待の送信',285,520,108,49]],
 worlds:[[0,'ワールドを選択',357,52,149,160],[1,'公開範囲',95,243,300,44],[3,'作成後の通知',169,517,340,52]],
 general:[[0,'マウス・キー操作',529,88,79,52],[1,'キー割り当て',330,221,224,162]],
 appearance:[[0,'配色',292,62,177,33],[1,'配色',475,62,177,33],[2,'配色',292,131,177,33],[3,'アクセント',286,274,187,72],[4,'スタイル',410,350,248,42]],
 advanced:[[0,'OSC のヘルプ',556,45,106,41],[1,'OSC を有効にする',429,191,210,221]],
 connect:[[0,'サイドバー',1,508,182,69],[1,'接続状況',12,348,188,105]]
}
let beat=0
export const shots=edit.map(([id,duration,page,action,note,parent])=>{
 const start=at(beat)
 beat+=duration
 const frames=at(beat)-start,example=details[id]
 const world=example?null:id==='credits'?'cafe':id
 return {id,start,frames,page,action,note,parent,world,window:!!page,example,unity:id==='deck'}
})
export const total=at(beat)
