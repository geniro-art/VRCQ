const paths={
 save:'M4 3h12l5 5v13H3V3ZM8 3v6h7V3M7 21v-8h10v8',
 chat:'M4 4h16v12h-9l-5 4v-4H4ZM8 9h8M8 12h5',
 pose:'M9.5 4.5a2.5 2.5 0 1 0 5 0 2.5 2.5 0 0 0-5 0ZM3 8l9 2 9-2M12 10v5l-5 7m5-7 5 7',
 doll:'M9 4.5a3 3 0 1 0 6 0 3 3 0 0 0-6 0ZM8 9h8l2 7h-3v6h-2v-5h-2v5H9v-6H6Z',
 joints:'M4 6a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0M15 18a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0M8.3 8 15.7 16',
 mirror:'M12 2v3m0 4v6m0 4v3M3 18h5V5ZM21 18h-5V5Z',
 fit:'M3 9V4h5m8 0h5v5m0 6v5h-5m-8 0H3v-5',
 redo:'M21 4v7h-7m6-1a8 8 0 1 0-1 8',
 undo:'M3 4v7h7m-6-1a8 8 0 1 1 1 8',
 keyframe:'M12 2 22 12 12 22 2 12Z',
 zoomIn:'M3 11a8 8 0 1 0 16 0 8 8 0 1 0-16 0M21 21l-4.3-4.3M11 8v6M8 11h6',
 grid:'M4 4h16v16H4ZM4 12h16M12 4v16',
 walk:'M11 4a2 2 0 1 0 4 0 2 2 0 1 0-4 0M13 9l-2 6 4 3 1 4M11 15l-1 3-4 4M7 13l2-4h4l2 3h3',
 // Lucide 9cb3934, adapted to share our SVG stroke and path renderer.
 // See ui/lucide-LICENSE.txt. Wink and surprise are variants of the smile.
 wink:'M14 10q1.5-2 3 0M16.472 15a6 6 0 01-8.943 0M9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 surprise:'M15 10V9M10 16a2 2 0 1 0 4 0a2 2 0 1 0-4 0ZM9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 smile:'M15 10V9M16.472 15a6 6 0 01-8.943 0M9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 grin:'M15 10V9M7.084 14.302a5.12 5.12 0 009.833 0 .24.24 0 00-.235-.302H7.32a.24.24 0 00-.235.302M9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 angry:'M15 12v-1.584M17 10a5 5 0 00-3 1M7 10a5 5 0 013 1M9 12v-1.584M9 17a5 5 0 016.001 0M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 frown:'M15 10V9M9 10V9M9 16a5 5 0 016 0M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 neutral:'M15 10V9M8 16h8M9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 face:'M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2M8 14s1.5 2 4 2 4-2 4-2M9 9h.01M15 9h.01',
 eye:'M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z',
 eyeClosed:'M15 18l-.722-3.25M2 8a10.645 10.645 0 0 0 20 0M20 15l-1.726-2.05M4 15l1.726-2.05M9 18l.722-3.25',
 // Lucide rectangle-goggles.
 headset:'M20 6a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-4a2 2 0 0 1-1.6-.8l-1.6-2.13a1 1 0 0 0-1.6 0L9.6 17.2A2 2 0 0 1 8 18H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z',
 shirt:'M20.38 3.46 16 2a4 4 0 0 1-8 0L3.62 3.46a2 2 0 0 0-1.34 2.23l.58 3.47a1 1 0 0 0 .99.84H6v10c0 1.1.9 2 2 2h8a2 2 0 0 0 2-2V10h2.15a1 1 0 0 0 .99-.84l.58-3.47a2 2 0 0 0-1.34-2.23z',
 glasses:'M2 15a4 4 0 1 0 8 0a4 4 0 1 0 -8 0ZM14 15a4 4 0 1 0 8 0a4 4 0 1 0 -8 0ZM14 15a2 2 0 0 0-2-2 2 2 0 0 0-2 2M2.5 13 5 7c.7-1.3 1.4-2 3-2M21.5 13 19 7c-.7-1.3-1.5-2-3-2',
 gem:'M10.5 3 8 9l4 13 4-13-2.5-6M17 3a2 2 0 0 1 1.6.8l3 4a2 2 0 0 1 .013 2.382l-7.99 10.986a2 2 0 0 1-3.247 0l-7.99-10.986A2 2 0 0 1 2.4 7.8l2.998-3.997A2 2 0 0 1 7 3zM2 9h20',
 palette:'M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8zM13 6.5a.5 .5 0 1 0 1 0a.5 .5 0 1 0 -1 0ZM17 10.5a.5 .5 0 1 0 1 0a.5 .5 0 1 0 -1 0ZM6 12.5a.5 .5 0 1 0 1 0a.5 .5 0 1 0 -1 0ZM8 7.5a.5 .5 0 1 0 1 0a.5 .5 0 1 0 -1 0Z',
 sparkles:'M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594zM20 2v4M22 4h-4M2 20a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z',
 hand:'M18 11V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2M14 10V4a2 2 0 0 0-2-2a2 2 0 0 0-2 2v2M10 10.5V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2v8M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15',
 fist:'M12.035 17.012a3 3 0 0 0-3-3l-.311-.002a.72.72 0 0 1-.505-1.229l1.195-1.195A2 2 0 0 1 10.828 11H12a2 2 0 0 0 0-4H9.243a3 3 0 0 0-2.122.879l-2.707 2.707A4.83 4.83 0 0 0 3 14a8 8 0 0 0 8 8h2a8 8 0 0 0 8-8V7a2 2 0 1 0-4 0v2a2 2 0 1 0 4 0M13.888 9.662A2 2 0 0 0 17 8V5a2 2 0 1 0-4 0M9 5a2 2 0 1 0-4 0v5M9 7V4a2 2 0 1 1 4 0v3.268',
 // Our own, drawn to match the two hands above.
 peace:'M9 12 6.2 4.6a1.9 1.9 0 0 1 3.6-1.3L12 9.5l2.2-6.2a1.9 1.9 0 0 1 3.6 1.3L15.3 11h1.2a2.5 2.5 0 0 1 2.5 2.5V15a7 7 0 0 1-7 7h-.5A6.5 6.5 0 0 1 5 15.5V14a2 2 0 0 1 2-2h4.5a1.8 1.8 0 0 1 0 3.6H10',
 headphones:'M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3',
 heart:'M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5',
 box:'M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16ZM3.3 7l8.7 5 8.7-5M12 22V12',
 // A square with a point on each corner. A shape key pulls in its right side.
 shapeKey:'M6 4h12M4 6v12M6 20h12M19.2 5.9q-7 6.1 0 12.2M2 4a2 2 0 1 0 4 0 2 2 0 1 0-4 0M18 4a2 2 0 1 0 4 0 2 2 0 1 0-4 0M2 20a2 2 0 1 0 4 0 2 2 0 1 0-4 0M18 20a2 2 0 1 0 4 0 2 2 0 1 0-4 0',
 folderOpen:'m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2',
 contrast:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM12 2v20M15 6v12m3-10v8',
 sun:'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
 droplet:'M12 2C9 6 5 10 5 14.5a7 7 0 1 0 14 0C19 10 15 6 12 2ZM8.5 14.5a3.5 3.5 0 0 0 3.5 3.4',
 timer:'M10 2h4M12 2v3M19 6l2 2M12 9v5l3 2M21 14a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z',
 cross:'M5 5l14 14M5 19 19 5',
 camera:'M3 7h4l2-3h6l2 3h4a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1ZM16 13a4 4 0 1 1-8 0 4 4 0 1 1 8 0Z',
 moon:'M21 13a9 9 0 0 1-10-10 9.1 9.1 0 1 0 10 10Z',
 folder:'M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2ZM3 10h18',
 chevron:'m9 6 6 6-6 6',
 dial:'M4 19a10 10 0 1 1 16 0M12 14l5-6M12 16a2 2 0 1 1 0-4 2 2 0 0 1 0 4',
 layers:'M12 3 2 8l10 5 10-5-10-5ZM2 12l10 5 10-5M2 16l10 5 10-5',
 cloud:'M17.5 19H7a5 5 0 1 1 1-9.9 6 6 0 0 1 11.6 1.6A4.2 4.2 0 0 1 17.5 19Z',
 globe:'M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0M2 12h20M12 2a16 16 0 0 0 0 20 16 16 0 0 0 0-20Z',
 compass:'M12 2v20M2 12h20M9 5l3-3 3 3m0 14-3 3-3-3M5 9l-3 3 3 3m14 0 3-3-3-3',
 sliders:'M3 7h3m6 0h9M3 17h9m6 0h3M6 7a3 3 0 1 0 6 0 3 3 0 1 0-6 0m6 10a3 3 0 1 0 6 0 3 3 0 1 0-6 0',
 trash:'M3 6h18M8 6V3h8v3M5 6l1 15h12l1-15M10 11v6M14 11v6',
 sync:'M21 3v6h-6M3 21v-6h6M3.5 9a9 9 0 0 1 15-3.3L21 9M3 15l2.5 3.3a9 9 0 0 0 15-3.3',
 avatar:'M8 7a4 4 0 1 0 8 0 4 4 0 1 0-8 0M4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1',
 arrow:'M12 20V4m-7 7 7-7 7 7',
 down:'m6 9 6 6 6-6',
 bolt:'M14 2 4 14h7l-1 8 10-12h-7Z',
 reset:'M3 4v6h6M4 10a8.5 8.5 0 1 1 1 8',
 edit:'m4 20 1-4.5L16.5 4a2.1 2.1 0 0 1 3 3L8 19ZM14.5 6l3.5 3.5',
 external:'M10 5H4v15h15v-6M14 4h6v6M20 4 9 15',
 doubleDown:'m6 5 6 6 6-6M6 13l6 6 6-6',
 check:'m5 12 5 5L20 7',
 pause:'M6 5h4v14H6ZM14 5h4v14h-4Z',
 play:'M6 5v14l14-7Z',
 popOut:'M10 5H4v15h15v-6M14 4h6v6M20 4l-9 9',
 windows:'M9 7V4h12v12h-3M3 9h12v12H3Z',
 mic:'M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0ZM5 10v1a7 7 0 0 0 14 0v-1M12 18v4',
 shield:'M12 2 4 5v6c0 5 3 8 8 11 5-3 8-6 8-11V5Z',
 keyboard:'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM6 9h.2M10 9h.2M14 9h.2M18 9h.2M6 12h.2M10 12h.2M14 12h.2M18 12h.2M9 15h6',
 add:'M4 12h16M12 4v16',upload:'M4 15v5h16v-5M12 16V3m-5 5 5-5 5 5',
 go:'M6 3v18l14-9Z',
 none:'M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0M5 5l14 14',
 glass:'M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM7 12l5-5M11 17l6-6',
 clear:'M3 8V5a2 2 0 0 1 2-2h3M16 3h3a2 2 0 0 1 2 2v3M21 16v3a2 2 0 0 1-2 2h-3M8 21H5a2 2 0 0 1-2-2v-3M12 3h.01M12 21h.01M3 12h.01M21 12h.01',
 wave:'M2 6q2.5-4 5 0t5 0 5 0 5 0M2 12q2.5-4 5 0t5 0 5 0 5 0M2 18q2.5-4 5 0t5 0 5 0 5 0',
 screen:'M4 3h16a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM8 22h8M12 18v4M6 8h12M6 13h12',
 cornerDefault:'M6 5h12a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V8a3 3 0 0 1 3-3Z',
 cornerSharp:'M3 5h18v14H3Z',
 cornerRound:'M10 5h4a7 7 0 0 1 0 14h-4a7 7 0 0 1 0-14Z',
 user:'M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0M9 10a3 3 0 1 0 6 0 3 3 0 1 0-6 0M6.2 18.5a7 7 0 0 1 11.6 0',
 link:'M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71',
 plug:'M12 22v-5M9 8V2M15 8V2M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z',
 unlink:'M18.84 12.25l1.72-1.71a5 5 0 0 0-7.07-7.07l-1.72 1.71M5.17 11.75l-1.71 1.71a5 5 0 0 0 7.07 7.07l1.71-1.71M8 2v3M2 8h3M16 19v3M19 16h3',
 logout:'M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9',
 info:'M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0M12 16v-5M12 8h.01',
 qr:'M3 3h6v6H3ZM15 3h6v6h-6ZM3 15h6v6H3ZM14 14h3v3M21 14v3M14 21h3M21 21h-1',
 panel:'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2ZM9 4v16',
 gear:'M12.2 2h-.4a2 2 0 0 0-2 2v.2a2 2 0 0 1-1 1.7l-.4.3a2 2 0 0 1-2 0l-.2-.1a2 2 0 0 0-2.7.7l-.2.4a2 2 0 0 0 .7 2.7l.2.1a2 2 0 0 1 1 1.7v.5a2 2 0 0 1-1 1.8l-.2.1a2 2 0 0 0-.7 2.7l.2.4a2 2 0 0 0 2.7.7l.2-.1a2 2 0 0 1 2 0l.4.3a2 2 0 0 1 1 1.7v.2a2 2 0 0 0 2 2h.4a2 2 0 0 0 2-2v-.2a2 2 0 0 1 1-1.7l.4-.3a2 2 0 0 1 2 0l.2.1a2 2 0 0 0 2.7-.7l.2-.4a2 2 0 0 0-.7-2.7l-.2-.1a2 2 0 0 1-1-1.8v-.5a2 2 0 0 1 1-1.7l.2-.1a2 2 0 0 0 .7-2.7l-.2-.4a2 2 0 0 0-2.7-.7l-.2.1a2 2 0 0 1-2 0l-.4-.3a2 2 0 0 1-1-1.7V4a2 2 0 0 0-2-2ZM9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0'
}
type SymbolName=keyof typeof paths
const icon=(name:SymbolName,n=17)=>`<svg aria-hidden="true" width="${n}" height="${n}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[name]}"/></svg>`

// Rows of the Pose page. Each has a faint part for context and a strong one for what
// the row changes. A dot marks a joint.
const HAND='M8 13v3a6 6 0 0 0 6 6 6 6 0 0 0 6-6v-3'
const FINGERS=['M8 17 3.5 12.5','M8 13V5.5','M12 13V3','M16 13V4.5','M20 13V8.5']
const FINGER='M3 21 8 12 14 7 21 6'
const rowIcons={
 x:['','M3 12h18M7 8l-4 4 4 4M17 8l4 4-4 4'],
 y:['','M12 3v18M8 7l4-4 4 4M8 17l4 4 4-4'],
 z:['','M5 19 19 5M5 13v6h6M13 5h6v6'],
 bend:['M4 3v11l11 7','M10 4a11 11 0 0 1 9 11M15.5 12l3.5 3.5 3-4'],
 twist:['M12 2v20','M8 8c-7 2-6 8 4 8s11-6 4-8M17.5 4 15 7.8l4 2'],
 side:['M12 21V11','M3.5 9a12 12 0 0 1 17 0M3.5 4v5h5M20.5 4v5h-5'],
 lift:['M2 12h9','M15 3.5a12 12 0 0 1 0 17M20 3.5h-5v5M20 20.5h-5v-5'],
 swing:['M12 3v10','M3.5 15a12 12 0 0 0 17 0M3.5 20v-5h5M20.5 20v-5h-5'],
 spread:['M12 21V5','M12 21 4.5 7M12 21 19.5 7M2 11l2.5-4L9 8.5M22 11l-2.5-4L15 8.5'],
 eyelid:['','M2 8a10.6 10.6 0 0 0 20 0M15 18l-.7-3.2M20 15l-1.7-2M4 15l1.7-2M9 18l.7-3.2'],
 person:['','M9 4.5a3 3 0 1 0 6 0 3 3 0 0 0-6 0M7 22v-7l-1-5h12l-1 5v7'],
 ...Object.fromEntries(FINGERS.map((finger,i)=>['finger'+i,[HAND+FINGERS.filter((_,j)=>j!==i).join(''),finger]])) as Record<`finger${0|1|2|3|4}`,string[]>,
 joint0:[FINGER,'M3 21h.01'],joint1:[FINGER,'M8 12h.01'],joint2:[FINGER,'M14 7h.01']
}
type RowIcon=keyof typeof rowIcons
/** `axis` takes the color of the arrow or ring that turns the same way. */
const rowIcon=(name:RowIcon,axis='')=>
 `<svg class="row-icon${name.startsWith('joint')?' dot':''}${axis&&' axis-'+axis}" aria-hidden="true" width="18" height="18" viewBox="0 0 24 24"><path d="${rowIcons[name][0]}"/><path d="${rowIcons[name][1]}"/></svg>`

// A body seen from behind, like one's own, so the left is on the left. The part is strong.
const BODY:Record<string,[string,string]|string>={
 head:'M9.5 4a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0',neck:'M12 6.5v2',chest:'M12 8.5v3',spine:'M12 11.5v3',hips:'M9.5 14.5h5',
 Shoulder:['M12 8.5H8','M12 8.5h4'],Arm:['M8 8.5 6.5 12','M16 8.5 17.5 12'],Elbow:['M6.5 12h.01','M17.5 12h.01'],
 Hand:['M5.5 15.5h.01','M18.5 15.5h.01'],Leg:['M9.5 14.5 9 18','M14.5 14.5 15 18'],Knee:['M9 18h.01','M15 18h.01'],Foot:['M8.5 22h.01','M15.5 22h.01']
}
const LIMBS='M12 6.5v8M8 8.5h8M8 8.5 6.5 12 5.5 15.5M16 8.5 17.5 12 18.5 15.5M9.5 14.5h5M9.5 14.5 9 18 8.5 22M14.5 14.5 15 18 15.5 22'
const EYES=['M7.5 11h.01','M16.5 11h.01'],FACE='M2.5 12a9.5 9.5 0 1 0 19 0 9.5 9.5 0 1 0-19 0'
/** `sides` are the marked sides: 0 for the left, 1 for the right. */
function partIcon(part:string,sides=[0,1]){
 const eye=part==='Eye',shape=eye?EYES:BODY[part]
 const strong=typeof shape==='string'?shape:sides.map(i=>shape[i]).join('')
 const dim=eye?FACE+EYES.join(''):LIMBS+(part==='head'?'':BODY.head)
 const dot=eye||['Elbow','Hand','Knee','Foot'].includes(part)
 return `<svg class="row-icon part${dot?' dot':''}" aria-hidden="true" width="18" height="18" viewBox="0 0 24 24"><path d="${dim}"/><path d="${strong}"/></svg>`
}
