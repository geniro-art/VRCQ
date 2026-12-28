// T-pose meshes share a bone palette. Pivots, rotations and skinning use
// Unity coordinates, even when the camera is on the far side of the model.
namespace Pose3D {
 export const add=(a:XYZ,b:XYZ):XYZ=>[a[0]+b[0],a[1]+b[1],a[2]+b[2]]
 export const mul=(a:XYZ,k:number):XYZ=>[a[0]*k,a[1]*k,a[2]*k]
 export const sub=(a:XYZ,b:XYZ):XYZ=>add(a,mul(b,-1))
 export const dot=(a:XYZ,b:XYZ)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2]
 export const cross=(a:XYZ,b:XYZ):XYZ=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]
 const unit=(p:XYZ)=>mul(p,1/(Math.hypot(...p)||1))
 export const rotate=([x,y,z,w]:Rotation,p:XYZ):XYZ=>{
   const axis:XYZ=[x,y,z],t=mul(cross(axis,p),2)
   return add(add(p,mul(t,w)),cross(axis,t))
 }
 const compose=(a:Rotation,b:Rotation):Rotation=>{
   const [x,y,z,w]=a,[i,j,k,r]=b
   return [w*i+x*r+y*k-z*j,w*j+y*r+z*i-x*k,w*k+z*r+x*j-y*i,w*r-x*i-y*j-z*k]
 }
 const turn=(a:number,axis:XYZ):Rotation=>[...mul(axis,Math.sin(a/2)),Math.cos(a/2)]
 const up:XYZ=[0,1,0],forward:XYZ=[0,0,1],right:XYZ=[1,0,0]
 export interface Model {
   bind:PoseFrame
   vertices:Float32Array
   indices:Uint32Array
 }
 // XYZ, normal, RGB and a single joint for each rigid shell.
 export const stride=10

 // Finger segments follow the wrist. All five have independent flexion,
 // and a sixth value sets the spread at the knuckles.
 export const digits=['Thumb','Index','Middle','Ring','Little']
 export function skin(model:Model,view:PoseView):Float32Array{
   const bind=model.bind,bones={...view.bones}
   for(const side of ['left','right']){
     const s=side==='right'?1:-1
     const values=[...view.frame[side+'Fingers'],...view.frame[side+'Grip']]
     digits.forEach((name,i)=>{
       let parent=side+'Hand'
       for(let j=0;j<3;j++){
         const key=side+name+j
         if(!bind[key])break
         const base=bones[parent]
         const p=add(base.p,rotate(base.q,sub(bind[key],bind[parent])))
         const bend=-s*values[i]/100*(i===0?.83:[1.25,1.52,1.08][j])
         const spread=j===0?s*(i===0?-0.26:(i-2.4)*0.24)*values[5]/100:0
         const q=compose(base.q,compose(turn(spread,up),turn(bend,forward)))
         bones[key]={p,q}
         parent=key
       }
     })
   }
   const out=new Float32Array(16*Object.keys(bind).length)
   Object.entries(bind).forEach(([name,pivot],i)=>{
     const {p,q}=bones[name],offset=sub(p,rotate(q,pivot))
     out.set([...rotate(q,right),0,...rotate(q,up),0,...rotate(q,forward),0,...offset,1],16*i)
   })
   return out
 }

 // A small articulated studio mannequin. Build it only when opening the
 // editor. Each lathe profile specifies distance, radii and optional offset.
 type Ring=[number,number,number,number?]
 export function mannequin(rig:PoseFrame):Model{
   // Work in mannequin units so small and large humanoids use the same
   // profiles. Scale back to the measured pivots before handing off to GL.
   const scale=rig.head[1]/1.525
   const bind:PoseFrame={},vertices:number[]=[],indices:number[]=[]
   for(const [key,p] of Object.entries(rig))bind[key]=mul(p,1/scale)
   const porcelain:XYZ=[.82,.855,.9],shell:XYZ=[.7,.77,.84],graphite:XYZ=[.19,.235,.29]
   const visor:XYZ=[.091,.14,.195],trim:XYZ=[.97,.54,.16],lights:XYZ=[1,.82,.49]
   let joint='hips'
   function shape(center:XYZ,rings:Ring[],color:XYZ,dir:XYZ=up,segments=24){
     const bone=Object.keys(bind).indexOf(joint)
     const v=unit(dir),u=unit(cross(v,Math.abs(v[2])>.99?right:forward)),w=unit(cross(u,v))
     const root=vertices.length/stride
     for(let i=0;i<rings.length;i++){
       const [h,a,b,d=0]=rings[i]
       const lo=rings[Math.max(i-1,0)],hi=rings[Math.min(i+1,rings.length-1)]
       for(let j=0;j<segments;j++){
         const angle=j*Math.PI*2/segments,c=Math.cos(angle),z=Math.sin(angle)
         const p=add(center,add(mul(v,h),add(mul(u,a*c),mul(w,b*z+d))))
         const axial=add(mul(v,hi[0]-lo[0]),add(mul(u,(hi[1]-lo[1])*c),mul(w,(hi[2]-lo[2])*z+(hi[3]??0)-(lo[3]??0))))
         const normal=unit(cross(axial,add(mul(u,-z*Math.max(a,.0001)),mul(w,c*Math.max(b,.0001)))))
         vertices.push(...mul(p,scale),...normal,...color,bone)
         if(i){
           const n=root+i*segments+j,m=root+i*segments+(j+1)%segments
           indices.push(n,m,m-segments,n,m-segments,n-segments)
         }
       }
     }
   }
   function oval(p:XYZ,x:number,y:number,z:number,color:XYZ,detail=12){
     const rings:Ring[]=[]
     for(let i=0;i<=detail;i++){
       const a=i*Math.PI/detail
       rings.push([-Math.cos(a)*y,Math.sin(a)*x,Math.sin(a)*z])
     }
     shape(p,rings,color,up,detail*2)
   }
   const ball=(p:XYZ,r:number)=>oval(p,r,r,r,graphite)
   function limb(end:string,proximal:number,distal:number,color:XYZ){
     const a=bind[joint],d=sub(bind[end],a),len=Math.hypot(...d)
     shape(a,[
       [0,0,0],[.012,proximal*.83,proximal*.8],[.034,proximal,proximal],
       [len*.36,proximal*.99,proximal*1.05],[len*.72,distal*1.13,distal*1.09],
       [len-.024,distal,distal],[len-.018,distal*.87,distal*.9],[len-.017,0,0]
     ],color,d)
   }
   function torso(end:string,span:number,width:number,rings:Ring[],color:XYZ){
     const pos=bind[joint],dir=sub(bind[end],pos)
     const length=Math.hypot(...dir)/span
     shape(pos,rings.map(([h,a,b])=>[h*length,a*width,b]),color,dir)
   }
   const hipWidth=Math.min(1.5,Math.max(.7,(bind.rightLeg[0]-bind.leftLeg[0])/.186))
   const chestWidth=Math.min(1.5,Math.max(.7,(bind.rightArm[0]-bind.leftArm[0])/.378))
   torso('spine',.115,hipWidth,[[-.084,0,0],[-.074,.092,.07],[-.04,.142,.1],[.019,.15,.103],[.06,.132,.089],[.087,.109,.08],[.092,0,0]],shell)
   oval(add(bind.hips,mul(sub(bind.spine,bind.hips),.78)),.105*hipWidth,.053,.076,graphite)
   joint='spine'
   torso('chest',.21,(hipWidth+chestWidth)/2,[[-.022,0,0],[-.017,.104,.073],[.016,.11,.08],[.093,.107,.075],[.147,.124,.088],[.19,.128,.084],[.191,0,0]],porcelain)
   oval(add(bind.spine,mul(sub(bind.chest,bind.spine),.83)),.132*chestWidth,.047,.089,graphite)
   joint='chest'
   torso('neck',.215,chestWidth,[[-.037,0,0],[-.027,.127,.087],[-.007,.138,.097],[.063,.165,.112],[.127,.176,.105],[.161,.156,.08],[.193,.084,.058],[.197,0,0]],porcelain)
   const light=add(bind.chest,mul(sub(bind.neck,bind.chest),.45))
   oval(add(light,[0,0,.105]),.021,.021,.008,graphite)
   oval(add(light,[0,0,.112]),.011,.011,.005,trim)
   joint='neck'
   oval(bind.neck,.052,Math.max(.089,bind.head[1]-bind.neck[1]),.05,graphite)
   joint='head'
   shape(bind.head,[[-.03,0,0,.033],[-.019,.048,.059,.027],[.023,.08,.092,.008],[.084,.097,.107],[.131,.09,.099],[.157,.076,.078],[.177,.05,.050],[.185,0,0]],porcelain,up,36)
   oval(add(bind.head,[0,.079,.056]),.091,.053,.067,visor,16)
   for(const s of [-1,1])oval(add(bind.head,[.034*s,.082,.117]),.008,.017,.005,lights,8)
   for(const s of [-1,1]){
     const side=s===1?'right':'left'
     joint=side+'Shoulder'
     const shoulder=bind[joint],arm=bind[side+'Arm']
     oval(mul(add(shoulder,arm),.5),Math.max(.04,Math.hypot(...sub(arm,shoulder))/2),.042,.056,shell)
     joint=side+'Arm'
     ball(bind[joint],.058)
     limb(side+'Elbow',.054,.039,porcelain)
     oval(add(bind[joint],[s*.063,0,0]),.011,.056,.057,trim)
     joint=side+'Elbow'
     ball(bind[joint],.038)
     limb(side+'Hand',.043,.027,shell)
     joint=side+'Hand'
     ball(bind[joint],.026)
     const wrist=bind[joint]
     oval(add(wrist,[s*.053,0,0]),.06,.023,.046,porcelain)
     digits.forEach((name,i)=>{
       const axis:XYZ=i===0?[.74*s,-.21,.64]:[s,0,(2.45-i)*.05]
       let base=add(wrist,[s*(i===0?.037:.091),i===0?-.007:0,[.029,.031,.011,-.01,-.03][i]])
       for(let j=0;j<3;j++){
         const length=[.84,1,1.09,1,.79][i]*[.036,.026,.022][j],r=.0108-j*.001
         joint=side+name+j
         bind[joint]=base
         oval(base,r,r,r,graphite,5)
         shape(base,[[0,0,0],[.005,r,r],[length-.006,r*.82,r*.82],[length,r*.68,r*.68],[length+.004,0,0]],porcelain,axis,10)
         base=add(base,mul(axis,length))
       }
     })
     joint=side+'Leg'
     ball(bind[joint],.079)
     limb(side+'Knee',.081,.055,porcelain)
     joint=side+'Knee'
     ball(bind[joint],.054)
     limb(side+'Foot',.06,.035,shell)
     joint=side+'Foot'
     ball(bind[joint],.035)
     shape(bind[joint],[[-.08,0,0,.052],[-.08,.053,.112,.052],[-.069,.059,.121,.052],[-.057,.06,.121,.052],[-.026,.05,.094,.027],[.009,.042,.056], [.018,0,0]],porcelain)
     oval(add(bind[joint],[0,-.073,.053]),.058,.01,.121,graphite)
   }
   for(const key of Object.keys(bind))bind[key]=rig[key]??mul(bind[key],scale)
   return {bind,vertices:new Float32Array(vertices),indices:new Uint32Array(indices)}
 }
}
