// Rendering is local and on demand. The orthographic camera is also the
// inverse mapping used by pointer gestures, so orbiting never changes a pose.
namespace Pose3D {
 /** From above enough to see the floor and the compass on it. */
 export const TILT=.26
 /** The reach of the rim that turns the view, around the head, in metres. */
 export const HALO=.3
 export class Camera {
   yaw=.23
   tilt=TILT
   zoom=1
   center:XYZ=[0,.86,0]
   width=1
   height=1
   get scale(){return Math.min(this.width/1.44,this.height/2.06)*this.zoom}
   get right():XYZ{return [-Math.cos(this.yaw),0,Math.sin(this.yaw)]}
   get eye():XYZ{return [Math.sin(this.yaw)*Math.cos(this.tilt),Math.sin(this.tilt),Math.cos(this.yaw)*Math.cos(this.tilt)]}
   get up(){return cross(this.right,this.eye)}
   project(p:XYZ):XYZ{
     const d=sub(p,this.center)
     return [this.width/2+dot(d,this.right)*this.scale,this.height/2-dot(d,this.up)*this.scale,dot(d,this.eye)]
   }
   delta(dx:number,dy:number,dz=0):XYZ{
     return mul(add(add(mul(this.right,dx),mul(this.up,-dy)),mul(this.eye,dz)),1/this.scale)
   }
   // Fit the entire surface including the fingertips and toes, and the rim around the head.
   fit(model:Model,view:PoseView){
     if(this.width<=1||this.height<=1)return
     const transforms=skin(model,view),right=this.right,up=this.up
     let left=Infinity,top=-Infinity,bottom=Infinity,end=-Infinity
     const v=model.vertices
     for(let i=0;i<v.length;i+=stride){
       const k=v[i+9]*16
       const p:XYZ=[0,1,2].map(j=>transforms[k+j]*v[i]+transforms[k+4+j]*v[i+1]+transforms[k+8+j]*v[i+2]+transforms[k+12+j]) as XYZ
       const u=dot(right,p),d=dot(up,p)
       left=Math.min(left,u)
       end=Math.max(end,u)
       top=Math.max(top,d)
       bottom=Math.min(bottom,d)
     }
     const {p,q}=view.bones.head,head=add(p,rotate(q,[0,.104,0]))
     left=Math.min(left,dot(right,head)-HALO)
     end=Math.max(end,dot(right,head)+HALO)
     top=Math.max(top,dot(up,head)+HALO)
     this.center=add(mul(right,(left+end)/2),mul(up,(bottom+top)/2))
     const size=Math.min(this.width/Math.max(.1,end-left),this.height/Math.max(.1,top-bottom))
     this.zoom=Math.max(.1,Math.min(20,this.zoom*size*.86/this.scale))
   }
   matrix(){
     const rows=[mul(this.right,2*this.scale/this.width),mul(this.up,2*this.scale/this.height),mul(this.eye,-.125)]
     return new Float32Array([0,1,2,3].flatMap(i=>[...rows.map(r=>i===3?-dot(r,this.center):r[i]),+(i===3)]))
   }
 }

 const vertex=`#version 300 es
 layout(location=0) in vec3 position;
 layout(location=1) in vec3 normal;
 layout(location=2) in vec3 color;
 layout(location=3) in float joint;
 layout(location=4) in float finish;
 uniform mat4 palette[51],camera,sunlight;
 // One bit for each joint under the pointer.
 uniform uvec2 marks;
 out vec3 n,tint,lit,grain;
 out float shine,wood,dye;
 flat out float mark;
 void main(){
   int j=int(joint);
   mat4 m=palette[j];
   mark=float((j<32?marks.x>>uint(j):marks.y>>uint(j-32))&1u);
   vec4 p=m*vec4(position,1.);
   n=mat3(m)*normal;
   tint=color;
   // Below zero is wood along Y or X, below -2.5 the same with stained joints.
   // Above one is the accent itself.
   shine=finish<0.?.34:fract(finish);
   dye=finish<-2.5?.5:step(1.,finish);
   wood=finish<0.?1.:0.;
   grain=abs(finish+2.)<.5||finish<-3.5?position.yzx:position.xzy;
   lit=(sunlight*vec4(p.xyz+normalize(n)*.004,1.)).xyz*.5+.5;
   gl_Position=camera*p;
 }`
 // A soft studio: a warm key light that casts shadows, a cool fill, and two
 // light panels that show up as reflections. The surroundings take the page
 // color, and a dark theme turns the room down and lights the outline.
 const EFFECTS=['NONE','LIQUID','GLASS','MICA','CLEAR','WAVE','CRT']
 const fragment=`#version 300 es
 precision highp float;
 precision highp sampler2DShadow;
 ${EFFECTS.map((name,i)=>'const int '+name+'='+i+';').join('')}
 in vec3 n,tint,lit,grain;
 in float shine,wood,dye;
 flat in float mark;
 uniform vec3 eye,sun,air,accent,alt;
 uniform int effect;
 uniform float night;
 uniform sampler2DShadow shade;
 out vec4 pixel;
 float shadow(){
   float sum=0.,texel=1.3/float(textureSize(shade,0).x);
   for(int x=-1;x<=1;x++)for(int y=-1;y<=1;y++)
     sum+=texture(shade,vec3(lit.xy+vec2(x,y)*texel,lit.z-.0012));
   return sum/9.;
 }
 float hash(vec3 p){return fract(sin(dot(p,vec3(12.99,78.23,37.72)))*43758.55);}
 float noise(vec3 p){
   vec3 i=floor(p),f=fract(p);
   f=f*f*(3.-2.*f);
   vec2 o=vec2(0.,1.);
   return mix(mix(mix(hash(i),hash(i+o.yxx),f.x),mix(hash(i+o.xyx),hash(i+o.yyx),f.x),f.y),
     mix(mix(hash(i+o.xxy),hash(i+o.yxy),f.x),mix(hash(i+o.xyy),hash(i+o.yyy),f.x),f.y),f.z);
 }
 // Growth rings around an axis beside the part, stretched along the grain.
 vec3 timber(vec3 base){
   float wave=noise(grain*vec3(9.,9.,2.5));
   float rings=length(grain.xy+vec2(.13,.21))*70.+wave*2.4;
   float band=smoothstep(.15,.95,fract(rings));
   float fiber=noise(grain*vec3(420.,420.,14.));
   return base*(1.04-.075*band-.11*fiber);
 }
 float panel(vec3 r,vec3 at,float size,float soft){return smoothstep(size-soft,size+soft,dot(r,at));}
 void main(){
   vec3 base=pow(tint,vec3(2.2));
   if(wood>.5)base=timber(base);
   float body=dot(base,vec3(.2126,.7152,.0722)),alpha=1.,gloss=shine;
   base=mix(base,accent*mix(1.,.35+body*1.3,wood),dye);
   vec3 N=normalize(n),R=reflect(-eye,N);
   float rim=pow(1.-max(0.,dot(N,eye)),2.);
   vec3 blend=mix(accent,alt,smoothstep(-.7,.7,N.x-N.y*.6));
   // The figure takes the material of the window: glass, mica, a colored wave
   // or a phosphor screen.
   if(effect==LIQUID||effect==GLASS||effect==CLEAR){
     vec3 pane=mix(vec3(.5+.4*(1.-night)),blend,effect==CLEAR?.3:.5);
     base=mix(base,pane,(effect==CLEAR?.35:.72)*(1.-dye*.6));
     alpha=mix(effect==LIQUID?.42:effect==GLASS?.6:.5,1.,min(1.,rim*1.5+dye*.35));
     // Thin sticks would vanish as clear glass.
     alpha=mix(alpha,1.,(1.-wood)*.7);
     gloss=effect==CLEAR?shine:1.;
   }else if(effect==MICA){
     base=mix(base,vec3(body)*mix(vec3(1.),accent*1.6,.4),.6*(1.-dye));
     gloss=.12;
   }else if(effect==WAVE){
     float crest=.5+.5*sin((grain.z+grain.x*.6)*26.+N.y*2.2);
     base=mix(base,mix(accent,alt,crest)*(.45+body),.5*(1.-dye));
   }else if(effect==CRT){
     base=mix(base,accent*(.2+body*1.5),.62*(1.-dye));
   }
   base=mix(base,accent,mark*.55);
   alpha=mix(alpha,1.,mark*.6);
   float facing=max(0.,dot(N,eye));
   float open=shadow();
   float key=max(0.,dot(N,sun))*open;
   float fill=max(0.,dot(N,normalize(vec3(-.8,.15,.55))));
   vec3 ambient=mix(vec3(.2,.21,.24),vec3(.48,.53,.6),N.y*.5+.5);
   ambient=mix(ambient,ambient*(.42+air*1.6),night);
   vec3 light=ambient*mix(.8,1.,open)+vec3(1.,.95,.88)*key*mix(.66,.6,night)+vec3(.6,.75,1.)*fill*.12;
   float fresnel=.04+.5*pow(1.-facing,5.);
   float soft=mix(.3,.05,gloss);
   vec3 room=mix(vec3(.2,.22,.26),vec3(.75,.82,.92),smoothstep(-.5,.9,R.y));
   room=mix(room,room*.25+air,night);
   room+=vec3(5.,4.8,4.5)*panel(R,normalize(vec3(.6,.75,.55)),.93,soft)*mix(.35,1.,open);
   room+=vec3(1.6,1.9,2.3)*panel(R,normalize(vec3(-.85,.35,.4)),.92,soft);
   float edge=pow(1.-facing,3.)*(.5+.5*N.y);
   vec3 color=base*light*(1.-fresnel)+room*fresnel*gloss
     +mix(vec3(.7,.85,1.)*.09,mix(vec3(.7,.85,1.),accent,.45)*.42,night)*edge;
   if(effect==LIQUID||effect==GLASS)color+=blend*rim*(effect==LIQUID?.55:.3);
   color+=accent*mark*(.16+rim*.7);
   if(effect==CRT)color*=mod(gl_FragCoord.y,3.)<1.?.62:1.;
   pixel=vec4(pow(min(color,1.),vec3(1./2.2))*alpha,alpha);
 }`
 const depthOnly=`#version 300 es
 void main(){}`

 function program(gl:WebGL2RenderingContext,pixels:string){
   const p=gl.createProgram()!
   for(const [type,source] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,pixels]] as const){
     const shader=gl.createShader(type)!
     gl.shaderSource(shader,source)
     gl.compileShader(shader)
     if(!gl.getShaderParameter(shader,gl.COMPILE_STATUS))throw new Error(gl.getShaderInfoLog(shader)??'Shader error')
     gl.attachShader(p,shader)
     gl.deleteShader(shader)
   }
   gl.linkProgram(p)
   if(!gl.getProgramParameter(p,gl.LINK_STATUS))throw new Error(gl.getProgramInfoLog(p)??'WebGL error')
   return p
 }

 // The key light sees the whole body at any pose, centered on the hips.
 const sun:XYZ=mul([.5,.78,.62],1/Math.hypot(.5,.78,.62))
 function sunlight(model:Model,view:PoseView){
   const side=mul([sun[2],0,-sun[0]],1/Math.hypot(sun[2],sun[0])) as XYZ
   const rows=[side,cross(sun,side),mul(sun,-1)],reach=1/(model.bind.head[1]*.85)
   const center=view.bones.hips.p
   return new Float32Array([0,1,2,3].flatMap(i=>[...rows.map(r=>(i===3?-dot(r,center):r[i])*reach),+(i===3)]))
 }

 function upload(gl:WebGL2RenderingContext,{vertices,indices}:Model){
   const vao=gl.createVertexArray()
   gl.bindVertexArray(vao)
   const v=gl.createBuffer(),e=gl.createBuffer()
   gl.bindBuffer(gl.ARRAY_BUFFER,v)
   gl.bufferData(gl.ARRAY_BUFFER,vertices,gl.STATIC_DRAW)
   gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,e)
   gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,indices,gl.STATIC_DRAW)
   let offset=0
   for(const [index,size] of [3,3,3,1,1].entries()){
     gl.enableVertexAttribArray(index)
     gl.vertexAttribPointer(index,size,gl.FLOAT,false,stride*4,offset)
     offset+=size*4
   }
   return {
     draw:()=>{
       gl.bindVertexArray(vao)
       gl.drawElements(gl.TRIANGLES,indices.length,gl.UNSIGNED_INT,0)
     },
     dispose:()=>{
       gl.deleteBuffer(v)
       gl.deleteBuffer(e)
       gl.deleteVertexArray(vao)
     }
   }
 }

 /** The part a mesh belongs to. Fingers move with their hand. */
 const owner=(view:PoseView,name:string)=>view.bones[name]?name:name.endsWith('Toes')?name.replace('Toes','Foot'):name.replace(/^(left|right).*/,'$1Hand')

 function renderer(canvas:HTMLCanvasElement){
   const gl=canvas.getContext('webgl2',{alpha:true,antialias:true})
   if(!gl)return
   const body=program(gl,fragment),caster=program(gl,depthOnly)
   const uniforms=(p:WebGLProgram)=>{
     const [palette,camera,light,eye,key,air,accent,alt,effect,night,marks]=['palette','camera','sunlight','eye','sun','air','accent','alt','effect','night','marks'].map(name=>gl.getUniformLocation(p,name))
     return {palette,camera,light,eye,key,air,accent,alt,effect,night,marks}
   }
   const seen=uniforms(body),cast=uniforms(caster)
   const size=2048,shade=gl.createTexture(),target=gl.createFramebuffer()
   gl.bindTexture(gl.TEXTURE_2D,shade)
   gl.texStorage2D(gl.TEXTURE_2D,1,gl.DEPTH_COMPONENT24,size,size)
   gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_COMPARE_MODE,gl.COMPARE_REF_TO_TEXTURE)
   for(const filter of [gl.TEXTURE_MIN_FILTER,gl.TEXTURE_MAG_FILTER])gl.texParameteri(gl.TEXTURE_2D,filter,gl.LINEAR)
   for(const wrap of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T])gl.texParameteri(gl.TEXTURE_2D,wrap,gl.CLAMP_TO_EDGE)
   gl.bindFramebuffer(gl.FRAMEBUFFER,target)
   gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.DEPTH_ATTACHMENT,gl.TEXTURE_2D,shade,0)
   gl.drawBuffers([gl.NONE])
   gl.enable(gl.DEPTH_TEST)
   gl.polygonOffset(2,2)
   let model:Model|undefined,mesh:ReturnType<typeof upload>|undefined
   return {
     draw:(current:Model,view:PoseView,camera:Camera,look:Look,lit:string)=>{
       if(current!==model){
         mesh?.dispose()
         model=current
         mesh=upload(gl,current)
       }
       const bones=skin(current,view),light=sunlight(current,view)
       // The shadow pass must not read the texture it writes.
       gl.bindTexture(gl.TEXTURE_2D,null)
       gl.bindFramebuffer(gl.FRAMEBUFFER,target)
       gl.viewport(0,0,size,size)
       gl.clear(gl.DEPTH_BUFFER_BIT)
       gl.enable(gl.POLYGON_OFFSET_FILL)
       gl.useProgram(caster)
       gl.uniformMatrix4fv(cast.palette,false,bones)
       gl.uniformMatrix4fv(cast.camera,false,light)
       mesh?.draw()
       gl.disable(gl.POLYGON_OFFSET_FILL)
       gl.bindFramebuffer(gl.FRAMEBUFFER,null)
       gl.bindTexture(gl.TEXTURE_2D,shade)
       gl.viewport(0,0,canvas.width,canvas.height)
       gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT)
       gl.useProgram(body)
       gl.uniformMatrix4fv(seen.palette,false,bones)
       gl.uniformMatrix4fv(seen.camera,false,camera.matrix())
       gl.uniformMatrix4fv(seen.light,false,light)
       gl.uniform3fv(seen.eye,camera.eye)
       gl.uniform3fv(seen.key,sun)
       gl.uniform3fv(seen.air,look.air.map(n=>n**2.2))
       gl.uniform3fv(seen.accent,look.accent.map(n=>n**2.2))
       gl.uniform3fv(seen.alt,look.alt.map(n=>n**2.2))
       gl.uniform1i(seen.effect,look.effect)
       gl.uniform1f(seen.night,+look.dark)
       const marks=[0,0]
       if(lit)Object.keys(current.bind).forEach((name,i)=>{if(owner(view,name)===lit)marks[i>>5]|=1<<(i&31)})
       gl.uniform2ui(seen.marks,marks[0]>>>0,marks[1]>>>0)
       mesh?.draw()
     },
     dispose:()=>{
       mesh?.dispose()
       gl.deleteFramebuffer(target)
       gl.deleteTexture(shade)
       gl.deleteProgram(body)
       gl.deleteProgram(caster)
     }
   }
 }

 // The figure and the room take their colors from the page. Painting one pixel
 // resolves any CSS color.
 let swatch:CanvasRenderingContext2D|undefined
 export function look():Look{
   const style=getComputedStyle(document.documentElement)
   swatch??=Object.assign(document.createElement('canvas'),{width:1,height:1}).getContext('2d',{willReadFrequently:true})!
   const [ink,muted,accent,alt,air]=['--ink','--muted','--accent','--alt','--page'].map(name=>{
     swatch!.fillStyle=style.getPropertyValue(name)
     swatch!.fillRect(0,0,1,1)
     return [...swatch!.getImageData(0,0,1,1).data].slice(0,3).map(n=>n/255) as XYZ
   })
   const {theme,effects}=document.documentElement.dataset
   // The stylesheet drops the effects in the same cases.
   const plain=matchMedia('(prefers-reduced-transparency:reduce),(forced-colors:active)').matches
   const effect=plain?0:Math.max(0,['none','liquid-glass','glass','mica','transparent','wave','crt'].indexOf(effects??''))
   return {ink,muted,accent,alt,air,dark:theme==='dark',effect}
 }
 const css=(color:XYZ)=>`rgb(${color.map(n=>Math.round(n*255)).join(' ')})`

 function floor(ctx:CanvasRenderingContext2D,camera:Camera,bones:PoseBones,dark:boolean,grid:boolean){
   const {width,height,scale}=camera
   ctx.clearRect(0,0,width,height)
   const [x,y]=camera.project([0,0,0])
   const ink=getComputedStyle(ctx.canvas).color
   const gradient=ctx.createRadialGradient(x,y,0,x,y,scale*1.45)
   gradient.addColorStop(0,ink)
   gradient.addColorStop(1,'transparent')
   ctx.strokeStyle=gradient
   ctx.lineWidth=1
   ctx.globalAlpha=.24
   ctx.beginPath()
   if(grid)for(let i=-14;i<=14;i++)for(const axis of [0,1]){
     const vertex=(t:number)=>camera.project(axis===0?[i/5,0,t]:[t,0,i/5])
     const [a,b]=vertex(-3),[c,d]=vertex(3)
     ctx.moveTo(a,b)
     ctx.lineTo(c,d)
   }
   ctx.stroke()
   for(const name of ['leftFoot','rightFoot']){
     const [u,v,w]=bones[name].p
     const [a,b]=camera.project([u,0,w+.04])
     ctx.save()
     ctx.translate(a,b)
     ctx.scale(scale*.29,scale*(.045+Math.abs(Math.sin(camera.tilt))*.2))
     ctx.globalAlpha=Math.max(.02,.4-Math.abs(v-.08)*.8)*(dark?1.7:1)
     const shadow=ctx.createRadialGradient(0,0,0,0,0,1)
     shadow.addColorStop(0,dark?'#000':'#172637')
     shadow.addColorStop(1,'transparent')
     ctx.fillStyle=shadow
     ctx.fillRect(-1,-1,2,2)
     ctx.restore()
   }
   ctx.globalAlpha=1
 }

 // WebView2 can have hardware acceleration disabled. Draw flat sticks then,
 // with all the same draggable pivots and camera controls.
 function skeleton(ctx:CanvasRenderingContext2D,camera:Camera,bones:PoseBones,look:Look,lit:string){
   ctx.lineCap='round'
   ctx.lineWidth=.021*camera.scale
   const line=(names:string[],color:XYZ)=>{
     ctx.strokeStyle=css(color)
     ctx.beginPath()
     for(const name of names){
       const [x,y]=camera.project(bones[name].p)
       ctx.lineTo(x,y)
     }
     ctx.stroke()
   }
   for(const [side,color] of [['left',look.muted],['right',look.ink]] as const){
     line(['chest','Shoulder','Arm','Elbow','Hand'].map((name,i)=>i?side+name:name),color)
     line(['hips','Leg','Knee','Foot'].map((name,i)=>i?side+name:name),color)
   }
   line(['hips','spine','chest','neck','head'],look.ink)
   const dot=(p:XYZ,r:number,color:XYZ)=>{
     const [x,y]=camera.project(p)
     ctx.fillStyle=css(color)
     ctx.beginPath()
     ctx.arc(x,y,r*camera.scale,0,Math.PI*2)
     ctx.fill()
   }
   dot(add(bones.head.p,rotate(bones.head.q,[0,.09,0])),.08,look.ink)
   for(const [name,{p}] of Object.entries(bones))dot(p,name===lit?.034:.019,look.accent)
 }

 export class Scene {
   private gl?:ReturnType<typeof renderer>
   private ground:HTMLCanvasElement
   private surface:HTMLCanvasElement
   grid=true
   private lifetime=new AbortController()
   private observer:ResizeObserver
   constructor(private root:HTMLElement,readonly camera:Camera,redraw:()=>void){
     this.ground=root.querySelector('.pose-ground')!
     this.surface=root.querySelector('.pose-surface')!
     const render=()=>{
       try{this.gl=renderer(this.surface)}catch{this.gl=undefined}
       root.classList.toggle('pose-wire',!this.gl)
     }
     render()
     const {signal}=this.lifetime
     this.surface.addEventListener('webglcontextlost',e=>{e.preventDefault();this.gl=undefined;root.classList.add('pose-wire');redraw()},{signal})
     this.surface.addEventListener('webglcontextrestored',()=>{render();redraw()},{signal})
     this.observer=new ResizeObserver(redraw)
     this.observer.observe(root)
   }
   draw(model:Model,view:PoseView,look:Look,lit=''){
     const {camera,root}=this,ratio=Math.min(2,devicePixelRatio)
     camera.width=root.clientWidth
     camera.height=root.clientHeight
     if(!camera.height||!camera.width)return
     for(const canvas of [this.ground,this.surface]){
       const width=Math.round(camera.width*ratio),height=Math.round(camera.height*ratio)
       if(canvas.width!==width||canvas.height!==height){canvas.width=width;canvas.height=height}
     }
     const ctx=this.ground.getContext('2d')!
     ctx.setTransform(ratio,0,0,ratio,0,0)
     floor(ctx,camera,view.bones,look.dark,this.grid)
     if(this.gl)this.gl.draw(model,view,camera,look,lit)
     else skeleton(ctx,camera,view.bones,look,lit)
     root.querySelectorAll<HTMLElement>('[data-joint]').forEach(button=>{
       const name=button.dataset.joint!
       const {p,q}=view.bones[name]
       const anchor=name==='head'?add(p,rotate(q,[0,.104,0])):p
       const [x,y,depth]=camera.project(anchor)
       button.classList.toggle('lit',name===lit)
       button.style.left=x+'px'
       button.style.top=y+'px'
       button.style.zIndex=String(20+Math.round(depth*10))
     })
   }
   /** The part drawn at a point of the stage, or one within a few pixels, as sticks are thin. */
   pick(model:Model,view:PoseView,x:number,y:number){
     const {camera}=this,bones=skin(model,view),v=model.vertices,{right,up,eye,scale}=camera
     const left=dot(camera.center,right)+(x-camera.width/2)/scale,top=dot(camera.center,up)+(camera.height/2-y)/scale
     const points=new Float32Array(v.length/stride*3)
     let near=10/scale,vertex=-1,front=-Infinity,face=-1
     for(let i=0,o=0;i<v.length;i+=stride,o+=3){
       const k=v[i+9]*16
       const p=[0,1,2].map(j=>bones[k+j]*v[i]+bones[k+4+j]*v[i+1]+bones[k+8+j]*v[i+2]+bones[k+12+j]) as XYZ
       points[o]=dot(p,right)-left
       points[o+1]=dot(p,up)-top
       points[o+2]=dot(p,eye)
       const far=Math.hypot(points[o],points[o+1])
       if(far<near){near=far;vertex=o/3}
     }
     for(let i=0;i<model.indices.length;i+=3){
       const [a,b,c]=[model.indices[i]*3,model.indices[i+1]*3,model.indices[i+2]*3]
       const ab=points[a]*points[b+1]-points[a+1]*points[b]
       const bc=points[b]*points[c+1]-points[b+1]*points[c]
       const ca=points[c]*points[a+1]-points[c+1]*points[a]
       const area=ab+bc+ca
       if(!area||ab*area<0||bc*area<0||ca*area<0)continue
       const depth=(points[a+2]*bc+points[b+2]*ca+points[c+2]*ab)/area
       if(depth>front){front=depth;face=a/3}
     }
     const hit=face<0?vertex:face
     return hit<0?'':owner(view,Object.keys(model.bind)[v[hit*stride+9]])
   }
   dispose(){
     this.observer.disconnect()
     this.gl?.dispose()
     this.lifetime.abort()
   }
 }
}
