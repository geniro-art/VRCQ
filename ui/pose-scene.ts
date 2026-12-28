// Rendering is local and on demand. The orthographic camera is also the
// inverse mapping used by pointer gestures, so orbiting never changes a pose.
namespace Pose3D {
 export class Camera {
   yaw=.23
   tilt=.105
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
   // Fit the entire surface including the fingertips and toes.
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
     this.center=add(mul(right,(left+end)/2),mul(up,(bottom+top)/2))
     const size=Math.min(this.width/Math.max(.1,end-left),this.height/Math.max(.1,top-bottom))
     this.zoom=Math.max(.1,Math.min(20,this.zoom*size*.83/this.scale))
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
 uniform mat4 palette[49],camera;
 out vec3 n,tint;
 void main(){
   mat4 m=palette[int(joint)];
   n=mat3(m)*normal;
   tint=color;
   gl_Position=camera*m*vec4(position,1.);
 }`
 const fragment=`#version 300 es
 precision highp float;
 in vec3 n,tint;
 uniform vec3 eye;
 out vec4 pixel;
 void main(){
   vec3 N=normalize(n);
   vec3 sun=normalize(vec3(.55,.8,.45));
   float key=max(0.,dot(N,sun));
   float sky=.52+.16*N.y;
   float rim=pow(max(0.,1.-abs(dot(N,eye))),3.);
   float spec=pow(max(0.,dot(N,normalize(sun+eye))),34.);
   vec3 light=vec3(.87,.94,1.)*sky+vec3(.48,.45,.42)*key;
   pixel=vec4(tint*light+vec3(.75,.9,1.)*(rim*.14+spec*.2),1.);
 }`

 function program(gl:WebGL2RenderingContext){
   const p=gl.createProgram()!
   for(const [type,source] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fragment]] as const){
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

 function upload(gl:WebGL2RenderingContext,{vertices,indices}:Model){
   const vao=gl.createVertexArray()
   gl.bindVertexArray(vao)
   const v=gl.createBuffer(),e=gl.createBuffer()
   gl.bindBuffer(gl.ARRAY_BUFFER,v)
   gl.bufferData(gl.ARRAY_BUFFER,vertices,gl.STATIC_DRAW)
   gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,e)
   gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,indices,gl.STATIC_DRAW)
   let offset=0
   for(const [index,size] of [3,3,3,1].entries()){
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

 function renderer(canvas:HTMLCanvasElement){
   const gl=canvas.getContext('webgl2',{alpha:true,antialias:true})
   if(!gl)return
   const p=program(gl)
   const loc=(key:string)=>gl.getUniformLocation(p,key)
   const eye=loc('eye'),palette=loc('palette'),projection=loc('camera')
   let model:Model|undefined,mesh:ReturnType<typeof upload>|undefined
   gl.useProgram(p)
   gl.enable(gl.DEPTH_TEST)
   return {
     draw:(current:Model,view:PoseView,camera:Camera)=>{
       if(current!==model){
         mesh?.dispose()
         model=current
         mesh=upload(gl,current)
       }
       gl.viewport(0,0,canvas.width,canvas.height)
       gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT)
       gl.uniformMatrix4fv(palette,false,skin(current,view))
       gl.uniformMatrix4fv(projection,false,camera.matrix())
       gl.uniform3fv(eye,camera.eye)
       mesh?.draw()
     },
     dispose:()=>{
       mesh?.dispose()
       gl.deleteProgram(p)
     }
   }
 }

 function floor(ctx:CanvasRenderingContext2D,camera:Camera,bones:PoseBones){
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
   for(let i=-14;i<=14;i++)for(const axis of [0,1]){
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
     ctx.globalAlpha=Math.max(.02,.4-Math.abs(v-.08)*.8)
     const shadow=ctx.createRadialGradient(0,0,0,0,0,1)
     shadow.addColorStop(0,'#172637')
     shadow.addColorStop(1,'transparent')
     ctx.fillStyle=shadow
     ctx.fillRect(-1,-1,2,2)
     ctx.restore()
   }
   ctx.globalAlpha=1
 }

 // WebView2 can have hardware acceleration disabled. Keep all the same
 // draggable pivots and camera controls in that case.
 function skeleton(ctx:CanvasRenderingContext2D,camera:Camera,bones:PoseBones){
   ctx.lineCap='round'
   for(const s of ['left','right']){
     for(const chain of [['head','neck','chest','spine','hips'],['chest',s+'Shoulder',s+'Arm',s+'Elbow',s+'Hand'],['hips',s+'Leg',s+'Knee',s+'Foot']]){
       const [x,y]=camera.project(bones[chain[0]].p)
       ctx.beginPath()
       ctx.moveTo(x,y)
       for(const key of chain.slice(1)){
         const [u,v]=camera.project(bones[key].p)
         ctx.lineTo(u,v)
       }
       ctx.lineWidth=(chain[0]==='head'?.16:.061)*camera.scale
       ctx.strokeStyle=s==='left'?'#849caf':'#577188'
       ctx.stroke()
     }
   }
 }

 export class Scene {
   private gl?:ReturnType<typeof renderer>
   private ground:HTMLCanvasElement
   private surface:HTMLCanvasElement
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
   draw(model:Model,view:PoseView){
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
     floor(ctx,camera,view.bones)
     if(this.gl)this.gl.draw(model,view,camera)
     else skeleton(ctx,camera,view.bones)
     root.querySelectorAll<HTMLElement>('[data-joint]').forEach(button=>{
       const name=button.dataset.joint!
       const {p,q}=view.bones[name]
       const anchor=name==='head'?add(p,rotate(q,[0,.104,0])):p
       const [x,y,depth]=camera.project(anchor)
       button.style.left=x+'px'
       button.style.top=y+'px'
       button.style.zIndex=String(20+Math.round(depth*10))
     })
   }
   dispose(){
     this.observer.disconnect()
     this.gl?.dispose()
     this.lifetime.abort()
   }
 }
}
