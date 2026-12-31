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
 export const compose=(a:Rotation,b:Rotation):Rotation=>{
   const [x,y,z,w]=a,[i,j,k,r]=b
   return [w*i+x*r+y*k-z*j,w*j+y*r+z*i-x*k,w*k+z*r+x*j-y*i,w*r-x*i-y*j-z*k]
 }
 export const turn=(a:number,axis:XYZ):Rotation=>[...mul(axis,Math.sin(a/2)),Math.cos(a/2)]
 const up:XYZ=[0,1,0],forward:XYZ=[0,0,1],right:XYZ=[1,0,0]
 export interface Model {
   bind:PoseFrame
   vertices:Float32Array
   indices:Uint32Array
 }
 // XYZ, normal, RGB, a single joint for each rigid shell, and its finish.
 // A positive finish is plain gloss. Wood is -1 with the grain running along
 // Y in the T-pose, and -2 along X for the arms.
 export const stride=11

 // Finger segments follow the wrist. All five have independent flexion,
 // and a sixth value sets the spread at the knuckles.
 export const digits=['Thumb','Index','Middle','Ring','Little']
 // The muscles of a finger at its three joints, from 1 stretched to -1 bent, and
 // its spread. The curl of the finger sets them, and its own values move each
 // from there. The same numbers are in src/pose/output.rs.
 export function fingerMuscles(frame:PoseFrame,side:string,i:number){
   const curl=[...frame[side+'Fingers'],...frame[side+'Grip']],spread=curl[5]
   const apart=[...frame[side+'Spread'],...frame[side+'SpreadEnd']][i],own=frame[side+digits[i]]
   const bases=(i?[1.67,1.81,1.81]:[.32,1.25,1.51]).map(range=>range*(1-curl[i]/100)-1)
   const fan=i?spread*.015-.5:spread*.01
   const limit=(n:number)=>Math.min(1,Math.max(-1,n))
   return {curl:[...bases,fan],own:[...bases.map((m,j)=>limit(m-own[j]*.02)),limit(fan+apart*.02)]}
 }
 // Radians for one muscle unit.
 const BEND=[[.35,.65,.6],[.75,.84,.6]],FAN=[.44,.35,.13,.13,.35]
 /** Every bone of the pose with its finger joints and toes. A fingertip counts as joint 3. */
 export function posed(model:Model,view:PoseView):PoseBones{
   const bind=model.bind,bones={...view.bones}
   for(const side of ['left','right']){
     const s=side==='right'?1:-1
     const values=[...view.frame[side+'Fingers'],...view.frame[side+'Grip']]
     digits.forEach((name,i)=>{
       if(!bind[side+name+0])return
       const {curl,own}=fingerMuscles(view.frame,side,i)
       let parent=side+'Hand'
       for(let j=0;j<4;j++){
         const key=side+name+j,base=bones[parent]
         const along=j<3?sub(bind[key],bind[parent]):mul(sub(bind[side+name+2],bind[side+name+1]),.85)
         const p=add(base.p,rotate(base.q,along))
         if(j===3){
           bones[key]={p,q:base.q}
           break
         }
         const flex=values[i]/100,apart=(own[3]-Math.max(-1,curl[3]))*FAN[i]
         const bend=flex*(i===0?.8:[1.25,1.52,1.08][j])+(curl[j]-own[j])*BEND[+(i>0)][j]
         let local:Rotation
         if(i===0){
           // Oppose the thumb at its base, then curl its two outer joints
           // across the palm. The other fingers curl around a different axis.
           const spread=.26*values[5]/100*(1-.8*flex)+apart
           local=j===0?compose(turn(-s*bend,forward),turn(s*(.64*flex-spread),up)):turn(s*bend,up)
         }else{
           const spread=j===0?(i-2.4)*.24*values[5]/100+(i>2?1:-1)*apart:0
           local=compose(turn(s*spread,up),turn(-s*bend,forward))
         }
         bones[key]={p,q:compose(base.q,local)}
         parent=key
       }
     })
     const toes=side+'Toes',foot=bones[side+'Foot']
     if(bind[toes])bones[toes]={
       p:add(foot.p,rotate(foot.q,sub(bind[toes],bind[side+'Foot']))),
       q:compose(foot.q,turn(view.frame[toes][0]*Math.PI/180,right))
     }
   }
   return bones
 }
 export function skin(model:Model,view:PoseView):Float32Array{
   const bind=model.bind,bones=posed(model,view)
   const out=new Float32Array(16*Object.keys(bind).length)
   Object.entries(bind).forEach(([name,pivot],i)=>{
     const {p,q}=bones[name],offset=sub(p,rotate(q,pivot))
     out.set([...rotate(q,right),0,...rotate(q,up),0,...rotate(q,forward),0,...offset,1],16*i)
   })
   return out
 }

 // Two figures share the pivots: the jointed wooden doll that artists draw
 // from, and bare sticks. Build one only when it is shown. Each ring gives the distance along the part, its
 // two radii, and optional offsets of its center to the front and the side.
 type Ring=[h:number,a:number,b:number,front?:number,side?:number]
 type Paint={color:XYZ;finish:number}
 type Surface=(h:number,angle:number)=>XYZ
 const lerpRings=(rings:Ring[])=>{
   const at=(i:number,k:number)=>rings[Math.min(rings.length-1,Math.max(0,i))][k]??0
   // Monotone tangents round the profile without swelling past its rings.
   const slope=(i:number,k:number)=>{
     const d=at(i,k)-at(i-1,k),e=at(i+1,k)-at(i,k)
     return d*e<=0?0:2*d*e/(d+e)
   }
   return (t:number)=>{
     const i=Math.min(rings.length-2,Math.floor(t)),x=t-i,y=1-x
     return [0,1,2,3,4].map(k=>at(i,k)*(1+2*x)*y*y+at(i+1,k)*x*x*(3-2*x)+slope(i,k)*x*y*y-slope(i+1,k)*x*x*y)
   }
 }
 export interface Look {ink:XYZ;muted:XYZ;accent:XYZ;alt:XYZ;air:XYZ;dark:boolean;effect:number}
 export function figure(kind:PoseFigure,rig:PoseFrame,look:Look):Model{
   // Work in mannequin units so small and large humanoids use the same
   // profiles. Scale back to the measured pivots before handing off to GL.
   const scale=rig.head[1]/1.525
   const bind:PoseFrame={},vertices:number[]=[],indices:number[]=[]
   for(const [key,p] of Object.entries(rig))bind[key]=mul(p,1/scale)
   let joint='hips'

   function grid(rows:number,cols:number,point:(i:number,j:number)=>XYZ,{color,finish}:Paint,facing?:(i:number,j:number)=>XYZ){
     const bone=Object.keys(bind).indexOf(joint),root=vertices.length/stride
     const points=Array.from({length:rows},(_,i)=>Array.from({length:cols},(_,j)=>point(i,j)))
     const normals=points.map((row,i)=>row.map((_,j)=>{
       if(facing)return facing(i,j)
       const along=sub(points[Math.min(rows-1,i+1)][j],points[Math.max(0,i-1)][j])
       return unit(cross(along,sub(row[(j+1)%cols],row[(j+cols-1)%cols])))
     }))
     // A closed end is one point, so it takes the direction of its neighbors.
     if(!facing)for(const [end,next] of [[0,1],[rows-1,rows-2]]){
       if(Math.hypot(...sub(points[end][0],points[end][cols>>1]))>1e-6)continue
       normals[end].fill(unit(normals[next].reduce(add)))
     }
     points.forEach((row,i)=>row.forEach((p,j)=>{
       vertices.push(...mul(p,scale),...normals[i][j],...color,bone,finish)
       if(!i)return
       const n=root+i*cols+j,m=root+i*cols+(j+1)%cols
       indices.push(n,m,m-cols,n,m-cols,n-cols)
     }))
   }
   // Power below one squares the section off, like a palm or a shoe.
   function loft(center:XYZ,rings:Ring[],paint:Paint,dir:XYZ=up,{cols=36,power=1,steps=5}={}):Surface{
     const v=unit(dir),u=unit(cross(v,Math.abs(v[2])>.99?right:forward)),w=unit(cross(u,v))
     const profile=lerpRings(rings)
     const bow=(n:number)=>Math.sign(n)*Math.abs(n)**power
     const place=(t:number,angle:number)=>{
       const [h,a,b,front,side]=profile(t)
       return add(center,add(mul(v,h),add(mul(u,a*bow(Math.cos(angle))+side),mul(w,b*bow(Math.sin(angle))+front))))
     }
     grid((rings.length-1)*steps+1,cols,(i,j)=>place(i/steps,j*Math.PI*2/cols),paint)
     return (h,angle)=>{
       let lo=0,hi=rings.length-1
       for(let n=0;n<22;n++){
         const mid=(lo+hi)/2
         if(profile(mid)[0]<h)lo=mid
         else hi=mid
       }
       return place(lo,angle)
     }
   }
   // Lay an inset on another shell. It follows the curve underneath.
   function inset(on:Surface,h:number,angle:number,height:number,width:number,lift:number,paint:Paint,power=.62){
     const bow=(n:number)=>Math.sign(n)*Math.abs(n)**power,cols=48,rows=11
     const spot=(i:number,j:number)=>{
       const r=Math.min(1,i/(rows-2)),a=j*Math.PI*2/cols
       return [h+height*r*bow(Math.sin(a)),angle+width*r*bow(Math.cos(a))]
     }
     const normal=(i:number,j:number)=>{
       const [y,x]=spot(i,j),e=.002
       return unit(cross(sub(on(y+e,x),on(y-e,x)),sub(on(y,x+.02),on(y,x-.02))))
     }
     grid(rows,cols,(i,j)=>{
       const [y,x]=spot(i,j)
       return add(on(y,x),mul(normal(i,j),i===rows-1?-.003:lift))
     },paint,normal)
   }
   function oval(p:XYZ,x:number,y:number,z:number,paint:Paint,detail=14){
     grid(detail+1,detail*2,(i,j)=>{
       const a=i*Math.PI/detail,b=j*Math.PI/detail
       return add(p,[Math.sin(a)*Math.cos(b)*x,-Math.cos(a)*y,Math.sin(a)*Math.sin(b)*z])
     },paint)
   }
   const ball=(p:XYZ,r:number,paint:Paint)=>oval(p,r,r,r,paint)
   const sides=[['left',-1],['right',1]] as const
   // Every finger has three segments that start where the last one ends.
   function fingers(side:string,s:number,segment:(base:XYZ,axis:XYZ,length:number,digit:number,part:number)=>void){
     const wrist=bind[side+'Hand']
     digits.forEach((name,i)=>{
       const axis:XYZ=i===0?[.74*s,-.21,.64]:[s,0,(2.45-i)*.05]
       let base=add(wrist,[s*(i===0?.037:.091),i===0?-.007:0,[.029,.031,.011,-.01,-.03][i]])
       for(let j=0;j<3;j++){
         const length=[.84,1,1.09,1,.79][i]*[.036,.026,.022][j]
         joint=side+name+j
         bind[joint]=base
         segment(base,axis,length,i,j)
         base=add(base,mul(axis,length))
       }
     })
   }

   function doll(){
     const beech:Paint={color:[.87,.7,.49],finish:-1},peg:Paint={color:[.71,.51,.32],finish:-3}
     const across=(paint:Paint):Paint=>({...paint,finish:paint.finish-1})
     const line:Paint={color:[.5,.34,.2],finish:.2}
     // Rings of a limb are fractions of its length, between two rounded ends.
     function limb(end:string,from:number,to:number,rings:Ring[],paint:Paint){
       const a=bind[joint],d=sub(bind[end],a),length=Math.hypot(...d),span=length-from-to
       const closed=(ring:Ring,h:number,k:number):Ring=>[h,ring[1]*k,ring[2]*k,ring[3]]
       const first=rings[0],last=rings.at(-1)!,edge=length-to
       loft(a,[
         closed(first,from,0),closed(first,from+.0015,.62),closed(first,from+.009,.92),
         ...rings.map(([h,...r]):Ring=>[from+.022+h*(span-.044),...r]),
         closed(last,edge-.009,.92),closed(last,edge-.0015,.62),closed(last,edge,0)
       ],paint,d)
     }
     function torso(end:string,span:number,width:number,rings:Ring[]){
       const pos=bind[joint],dir=sub(bind[end],pos),length=Math.hypot(...dir)/span
       loft(pos,rings.map(([h,a,b,d]):Ring=>[h*length,a*width,b,d]),beech,dir,{cols:52})
     }
     const hipWidth=Math.min(1.5,Math.max(.7,(bind.rightLeg[0]-bind.leftLeg[0])/.186))
     const chestWidth=Math.min(1.5,Math.max(.7,(bind.rightArm[0]-bind.leftArm[0])/.378))
     joint='hips'
     torso('spine',.115,hipWidth,[[-.098,0,0],[-.096,.034,.034],[-.084,.066,.06],[-.05,.106,.083],[-.005,.127,.092],[.035,.122,.086],
       [.066,.098,.07],[.081,.066,.05],[.086,.032,.026],[.087,0,0]])
     joint='spine'
     const waist=mul(add(bind.spine,bind.chest),.5)
     oval(add(waist,[0,-.014,0]),.078*(hipWidth+chestWidth)/2,Math.hypot(...sub(bind.chest,bind.spine))*.6,.063,peg,20)
     joint='chest'
     torso('neck',.215,chestWidth,[[-.072,0,0],[-.07,.036,.03],[-.059,.073,.057],[-.03,.105,.08,.003],[.025,.128,.095,.006],[.08,.142,.098,.006],
       [.125,.14,.088,.002],[.16,.117,.068,-.003],[.184,.076,.047,-.006],[.196,.036,.025,-.007],[.199,0,0,-.007]])
     joint='neck'
     loft(bind.neck,[[-.04,0,0],[-.039,.031,.031],[-.01,.03,.03],[.02,.0265,.0265],[bind.head[1]-bind.neck[1]+.012,.0265,.0265],[bind.head[1]-bind.neck[1]+.013,0,0]],peg)
     joint='head'
     const head=loft(bind.head,[[-.034,0,0,.022],[-.0325,.017,.019,.022],[-.025,.035,.039,.02],[-.005,.055,.063,.014],[.03,.07,.082,.007],[.07,.077,.092,.002],
       [.108,.074,.089,-.001],[.14,.06,.073,-.004],[.162,.039,.047,-.006],[.1725,.018,.022,-.006],[.175,0,0,-.006]],beech,up,{cols:56,steps:6})
     // The guide lines artists sketch on a head also show which way it faces.
     inset(head,.066,Math.PI/2,.074,.015,.0007,line,1)
     inset(head,.07,Math.PI/2,.0012,.8,.0008,line,1)
     for(const [side,s] of sides){
       joint=side+'Shoulder'
       const shoulder=bind[joint],arm=bind[side+'Arm']
       oval(mul(add(shoulder,arm),.5),Math.max(.04,Math.hypot(...sub(arm,shoulder))/2),.025,.029,across(peg))
       joint=side+'Arm'
       ball(bind[joint],.0405,across(peg))
       limb(side+'Elbow',.026,.02,[[0,.034,.035],[.2,.0405,.0415],[.5,.0375,.0385],[.85,.03,.031],[1,.028,.029]],across(beech))
       joint=side+'Elbow'
       ball(bind[joint],.0285,across(peg))
       limb(side+'Hand',.019,.013,[[0,.0275,.0285],[.2,.034,.035],[.5,.031,.032],[.85,.0215,.0235],[1,.0195,.0215]],across(beech))
       joint=side+'Hand'
       const wrist=bind[joint]
       ball(wrist,.0195,across(peg))
       loft(wrist,[[.008,0,0],[.009,.012,.016],[.016,.016,.0235,.001],[.04,.018,.0335,.005],[.066,.0165,.0405,.002],[.084,.0135,.0405],[.0935,.0095,.036],[.096,0,0]],across(beech),[s,0,0],{power:.86})
       oval(add(wrist,[s*.036,-.006,.027]),.023,.0135,.0155,across(beech),10)
       fingers(side,s,(base,axis,length,digit,part)=>{
         const r=(digit===0?.0112:digit===4?.0088:.01)-part*.0009,tip=part===2?.004:0
         oval(base,r*.9,r*.9,r*.9,across(peg),7)
         loft(base,[[.002,0,0],[.0025,r*.7,r*.7],[.0055,r,r],[length*.55,r*.95,r*.95],[length-.004+tip/2,r*.86,r*.86],[length-.001+tip,r*.58,r*.58],[length+tip,0,0]],across(beech),axis,{cols:16,steps:3})
       })
       joint=side+'Leg'
       ball(bind[joint],.059,peg)
       limb(side+'Knee',.03,.03,[[0,.054,.058],[.18,.0665,.071,.002],[.45,.063,.067,.004],[.8,.048,.05,.002],[1,.042,.044]],beech)
       joint=side+'Knee'
       ball(bind[joint],.0415,peg)
       limb(side+'Foot',.028,.02,[[0,.04,.042],[.2,.048,.052,-.006],[.45,.0435,.048,-.007],[.8,.031,.033,-.002],[1,.0275,.029]],beech)
       joint=side+'Foot'
       const ankle=bind[joint]
       ball(ankle,.0275,peg)
       // A wedge from heel to toe on a flat sole, parted at the ball of the foot.
       const sole=(rings:readonly (readonly [number,number,number])[])=>loft(ankle,rings.map(([h,a,b]):Ring=>[h,a,b,0,-.082+a]),beech,forward,{power:.84})
       sole([[-.056,.014,0],[-.0545,.018,.014],[-.045,.0255,.0265],[-.02,.031,.0335],[.02,.0295,.037],[.07,.0215,.0425],[.0835,.0196,.0425],[.0875,.016,.036],[.088,.014,0]])
       joint=side+'Toes'
       bind[joint]=add(ankle,[0,-.066,.09])
       sole([[.0885,.013,0],[.089,.0155,.036],[.093,.0184,.0425],[.115,.0155,.0425],[.145,.012,.033],[.158,.009,.018],[.16,.008,0]])
     }
   }

   // Every pivot is a dot, and a plain rod joins it to the next. The left side
   // is fainter, so the sides stay apart when they cross.
   function sticks(){
     const rod=(from:XYZ,to:XYZ,r:number,paint:Paint,cols=14)=>{
       const d=sub(to,from),length=Math.hypot(...d)
       if(length>1e-4)loft(from,[[0,0,0],[0,r,r],[length,r,r],[length,0,0]],paint,d,{cols,steps:1})
     }
     const solid=(color:XYZ):Paint=>({color,finish:.25})
     const middle=solid(look.ink),dots:Paint={color:look.accent,finish:1.25},thick=.0095,dot=.019
     const chain=(names:string[],paint:Paint)=>names.forEach((name,i)=>{
       joint=name
       ball(bind[name],dot,dots)
       if(names[i+1])rod(bind[name],bind[names[i+1]],thick,paint)
     })
     chain(['hips','spine','chest','neck','head'],middle)
     joint='head'
     const face=add(bind.head,[0,.09,0])
     oval(face,.072,.086,.08,middle,20)
     // A short nose shows which way the head faces.
     rod(add(face,[0,-.008,.07]),add(face,[0,-.008,.115]),.008,dots)
     for(const [side,s] of sides){
       const paint=side==='right'?middle:solid(look.muted)
       joint='chest'
       rod(bind.chest,bind[side+'Shoulder'],thick,paint)
       joint='hips'
       rod(bind.hips,bind[side+'Leg'],thick,paint)
       chain([side+'Shoulder',side+'Arm',side+'Elbow',side+'Hand'],paint)
       chain([side+'Leg',side+'Knee',side+'Foot'],paint)
       const ankle=bind[side+'Foot'],heel=add(ankle,[0,-.074,-.035]),toe=add(ankle,[0,-.074,.135])
       rod(ankle,heel,thick*.8,paint)
       const ball=add(ankle,[0,-.074,.08])
       rod(ankle,ball,thick*.8,paint)
       rod(heel,ball,thick*.8,paint)
       joint=side+'Toes'
       bind[joint]=ball
       rod(ball,toe,thick*.8,paint)
       fingers(side,s,(base,axis,length,_digit,part)=>{
         if(!part){
           const own=joint
           joint=side+'Hand'
           rod(bind[joint],base,.0045,paint,8)
           joint=own
         }
         oval(base,.0062,.0062,.0062,dots,6)
         rod(base,add(base,mul(axis,length)),.0045,paint,8)
       })
     }
   }
   if(kind==='sticks')sticks()
   else doll()
   for(const key of Object.keys(bind))bind[key]=rig[key]??mul(bind[key],scale)
   return {bind,vertices:new Float32Array(vertices),indices:new Uint32Array(indices)}
 }
}
