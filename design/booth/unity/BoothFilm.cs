// Renders the game-side illustration in the same photo project as BoothShots.
// All times are frame indices, independent of the editor's playback speed.
using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using UnityEditor;
using UnityEngine;
using UnityEngine.Animations;
using UnityEngine.Playables;
using UnityEngine.Rendering;

public static partial class BoothShots {
  const int Width=1200, Height=1080;
  const string Output="VrcqFilm/";
  static readonly List<Transform> glints=new List<Transform>();
  static readonly List<Light> lights=new List<Light>();

  // A waterside café. Keep the central aisle open for the walk and the
  // foreground free of props when the camera moves in for a portrait.
  static void Terrace(){
    Stage();
    world.SetActive(false);
    world=new GameObject("Terrace");
    var rng=new System.Random(213);
    float R(float min,float max)=>Mathf.Lerp(min,max,(float)rng.NextDouble());
    Transform Add(PrimitiveType shape,Vector3 p,Vector3 s,Material m)=>Put(shape,p,s,m).transform;
    Transform Box(float x,float y,float z,float w,float h,float d,Material m)=>Add(PrimitiveType.Cube,new Vector3(x,y,z),new Vector3(w,h,d),m);
    Transform Ball(Vector3 p,float r,Material m)=>Add(PrimitiveType.Sphere,p,Vector3.one*r,m);
    Transform Pole(float x,float h,float z,float r,Material m)=>Add(PrimitiveType.Cylinder,new Vector3(x,h/2,z),new Vector3(r,h/2,r),m);
    Material oak=Mat("#b47c53"),rail=Mat("#446076"),ivory=Mat("#fff5da"),copper=Mat("#dc7b44"),blue=Mat("#458992");
    var boards=Enumerable.Range(0,4).Select(i=>Mat(new[]{"#e4c396","#e7c99f","#e9c9a0","#f2d4ac"}[i])).ToArray();
    for(int i=0;i<42;i++) Box(0,-.07f,-4.1f+i*.20f,16,.14f,.197f,boards[rng.Next(4)]);
    Box(0,-.18f,0,16,.1f,8.4f,oak);
    Box(0,.83f,-4,16,.07f,.1f,oak);
    for(int i=0;i<3;i++)Box(0,.19f+.20f*i,-4,16,.017f,.022f,rail);
    for(int i=-8;i<=8;i++)Pole(i,.83f,-4,.055f,rail);
    var water=Mat("#47b9ce",.32f);
    Box(0,-1.04f,0,290,.1f,270,water);
    var gleam=Glow("#d4faff",.8f);
    for(int i=0;i<140;i++)glints.Add(Box(R(-34,34),-.975f,R(-42,-5),R(.2f,1.7f),.005f,R(.032f,.11f),gleam));
    Material island=Mat("#487d82"),ridge=Mat("#558397"),cloud=Glow("#f1fbff",.43f);
    for(int i=0;i<16;i++){
      float x=-85+i*11;
      Add(PrimitiveType.Sphere,new Vector3(x,-3,R(-83,-65)),new Vector3(R(28,53),R(13,27),R(18,40)),ridge);
      if(Mathf.Abs(x)>12)Add(PrimitiveType.Sphere,new Vector3(x,-3,R(-53,-41)),new Vector3(R(15,32),R(9,17),18),island);
      if(i%3==0)for(int j=0;j<5;j++)
        Add(PrimitiveType.Sphere,new Vector3(x+j*3,R(10,13),-56),new Vector3(R(11,19),R(4,7),9),cloud);
    }
    // Patio lights hang from a shallow catenary above the water.
    var bulb=Glow("#ffdb9e",1.25f);
    for(int i=-2;i<=1;i++)Pole(i*3+1.5f,2.72f,-3.62f,.056f,oak);
    for(int i=-2;i<1;i++){
      Vector3 At(float f)=>new Vector3((i+f)*3+1.5f,2.67f-1.55f*f*(1-f),-3.62f);
      for(int j=0;j<12;j++){
        var a=At(j/12f);var b=At((j+1)/12f);
        var bar=Add(PrimitiveType.Cylinder,(a+b)/2,new Vector3(.011f,(a-b).magnitude*.505f,.011f),rail);
        bar.up=(a-b).normalized;
        if(j%2==0){Box(a.x,a.y-.055f,a.z,.034f,.11f,.034f,rail); Ball(a-Vector3.up*.14f,.097f,bulb);}
      }
      var light=new GameObject("String light").AddComponent<Light>();
      light.transform.position=At(.5f)-Vector3.up*.3f;light.color=new Color(1,.56f,.22f);
      light.range=4.5f;lights.Add(light);
    }
    var leaves=new[]{Mat("#348668"),Mat("#5da163"),Mat("#91bf63")};
    var flowers=new[]{Mat("#ff9987"),Mat("#ffe2b2"),Mat("#fff4f6"),Mat("#e789a0")};
    foreach(int sign in new[]{-1,1}){
      float x=sign*2.4f,z=-2.55f;
      // Bicolour sunshades, pedestal tables and stools.
      Pole(x,2.03f,z,.045f,oak);
      Pole(x,.68f,z,.09f,ivory);
      Add(PrimitiveType.Cylinder,new Vector3(x,.72f,z),new Vector3(1.08f,.036f,1.08f),ivory);
      for(int i=0;i<16;i++){
        var a=Quaternion.Euler(0,22.5f*i,0);
        var panel=Add(PrimitiveType.Cube,new Vector3(x,1.942f,z)+a*Vector3.forward*.53f,new Vector3(.45f,.034f,1.09f),i%2==0?ivory:sign>0?blue:copper);
        panel.rotation=a*Quaternion.Euler(14,0,0);
      }
      Ball(new Vector3(x,2.12f,z),.15f,ivory);
      foreach(var k in new[]{-.77f,.77f}){
        Pole(x+k,.44f,z+.25f,.07f,rail);
        Add(PrimitiveType.Cylinder,new Vector3(x+k,.45f,z+.25f),new Vector3(.47f,.05f,.47f),oak);
      }
      for(int t=0;t<3;t++){
        float tx=sign*(1.35f+t*1.23f),tz=-3.35f;
        Box(tx,.16f,tz,1.17f,.32f,.46f,oak);
        Box(tx,.31f,tz,1.2f,.045f,.49f,ivory);
        for(int i=0;i<20;i++){
          var p=new Vector3(tx+R(-.45f,.45f),R(.38f,.54f),tz+R(-.13f,.13f));
          Ball(p,R(.19f,.31f),leaves[i%3]);
          Ball(p+new Vector3(0,.119f,.06f),R(.076f,.13f),flowers[rng.Next(4)]);
        }
      }
    }
    // Static combining keeps hundreds of small deck details inexpensive.
    StaticBatchingUtility.Combine(world.GetComponentsInChildren<Renderer>().Where(r=>!glints.Contains(r.transform)).Select(r=>r.gameObject).ToArray(),world);
  }

  static float Ramp(float a,float b,float t)=>Mathf.SmoothStep(0,1,Mathf.InverseLerp(a,b,t));
  static void SetKey(GameObject actor,string key,float value){
    foreach(var mesh in actor.GetComponentsInChildren<SkinnedMeshRenderer>(true)){
      int i=mesh.sharedMesh.GetBlendShapeIndex(key);
      if(i>=0)mesh.SetBlendShapeWeight(i,value);
    }
  }
  // Pose clips are sampled on the avatar's Humanoid rig, not on the rendered image.
  sealed class Performer : IDisposable {
    public GameObject model;
    Animator animator;
    PlayableGraph graph;
    AnimationLayerMixerPlayable layers;
    AnimationClipPlayable body,greeting;
    HumanPoseHandler human;
    HumanPose pose;
    readonly Dictionary<string,List<(SkinnedMeshRenderer,int,float)>> expressions=new Dictionary<string,List<(SkinnedMeshRenderer,int,float)>>();
    public Performer(string clip="proxy_stand_still",string prefab=Outfit){
      model=Actor(clip,0,Vector3.zero,0,null,null,1,prefab);
      animator=model.GetComponent<Animator>();
      // A batch may render a whole shot in a single Editor update. Unity
      // otherwise reuses the first frame's skin and blend shapes throughout.
      foreach(var skin in model.GetComponentsInChildren<SkinnedMeshRenderer>())skin.forceMatrixRecalculationPerRender=true;
      human=new HumanPoseHandler(animator.avatar,model.transform);
      graph=PlayableGraph.Create();graph.SetTimeUpdateMode(DirectorUpdateMode.Manual);
      layers=AnimationLayerMixerPlayable.Create(graph,3);
      AnimationClipPlayable Connect(string name,int n){
        var animation=AnimationClipPlayable.Create(graph,Find<AnimationClip>(name));
        animation.SetSpeed(0);animation.SetApplyFootIK(false);animation.SetApplyPlayableIK(false);
        layers.ConnectInput(n,animation,0,n==0?1f:0f);
        return animation;
      }
      body=Connect(clip,0);
      greeting=Connect("proxy_stand_wave",1);
      Connect("proxy_hands_peace",2);
      var mask=new AvatarMask();
      for(var part=AvatarMaskBodyPart.Root;part<AvatarMaskBodyPart.LastBodyPart;part++)mask.SetHumanoidBodyPartActive(part,part==AvatarMaskBodyPart.RightFingers);
      layers.SetLayerMaskFromAvatarMask(2,mask);
      AnimationPlayableOutput.Create(graph,"avatar",animator).SetSourcePlayable(layers);
    }
    public void Draw(float t,Vector3 p,float yaw,float wave,float peace,float waveTime=.9f,float scale=1,float size=0){
      model.transform.SetPositionAndRotation(Vector3.zero,Quaternion.identity);
      model.transform.localScale=Vector3.one;
      body.SetTime(t%body.GetAnimationClip().length);greeting.SetTime(waveTime);
      layers.SetInputWeight(1,wave);layers.SetInputWeight(2,peace);
      graph.Evaluate(0);
      human.GetHumanPose(ref pose);
      pose.muscles[2]+=.026f*Mathf.Sin(t*2.4f);
      pose.muscles[9]+=.042f*Mathf.Sin(t*2.1f);
      pose.muscles[10]+=.052f*Mathf.Cos(t*1.7f);
      pose.muscles[11]+=.055f*Mathf.Sin(t*1.55f);
      pose.muscles[4]+=.03f*Mathf.Cos(t*2.5f);
      if(size>0){pose.muscles[48]=-.28f;pose.muscles[49]=.73f;pose.muscles[51]=-.31f;
        for(int i=75;i<95;i++)if((i-75)%4!=1)pose.muscles[i]=Mathf.Lerp(pose.muscles[i],-.52f,size);}
      human.SetHumanPose(ref pose);
      model.transform.SetPositionAndRotation(p,Quaternion.Euler(0,yaw,0));model.transform.localScale=Vector3.one*scale;
      foreach(var set in expressions.Values)foreach(var (r,index,v) in set)r.SetBlendShapeWeight(index,0);
    }
    public void Mood(string name,float weight=1){
      if(weight<=0)return;
      if(!expressions.TryGetValue(name,out var set)){
        expressions[name]=set=new List<(SkinnedMeshRenderer,int,float)>();
        var clip=AssetDatabase.LoadAssetAtPath<AnimationClip>(Faces+name+".anim");
        foreach(var b in AnimationUtility.GetCurveBindings(clip)){
          if(!b.propertyName.StartsWith("blendShape."))continue;
          var r=model.transform.Find(b.path)?.GetComponent<SkinnedMeshRenderer>();if(!r)continue;
          int i=r.sharedMesh.GetBlendShapeIndex(b.propertyName.Substring(11));if(i<0)continue;
          set.Add((r,i,AnimationUtility.GetEditorCurve(clip,b).Evaluate(clip.length)));
        }
      }
      foreach(var (r,index,v) in set)if(v!=0)r.SetBlendShapeWeight(index,Mathf.Clamp(r.GetBlendShapeWeight(index)+weight*v,0,100));
    }
    public void Dispose(){graph.Destroy();human.Dispose();}
  }

  static void Sequence(string id,int frames,bool proof,Texture2D pixels){
    Clear();
    bool dusk=new[]{"friends","worlds","general","appearance","advanced","end"}.Contains(id);
    Day();
    sun.transform.rotation=Quaternion.Euler(45,202,0);
    sun.shadowStrength=.52f;
    if(dusk){sun.color=new Color(1,.74f,.56f);sun.intensity=.86f;sun.transform.rotation=Quaternion.Euler(18,220,0);}
    RenderSettings.skybox.SetFloat("_AtmosphereThickness",dusk?1.28f:.74f);
    RenderSettings.skybox.SetFloat("_Exposure",dusk?1.04f:1.48f);
    RenderSettings.fog=true;RenderSettings.fogMode=FogMode.ExponentialSquared;
    RenderSettings.fogDensity=.014f;RenderSettings.fogColor=dusk?new Color(.98f,.71f,.63f):new Color(.79f,.9f,1);
    foreach(var l in lights)l.intensity=dusk?1.45f:0;
    bool together=id=="friends"||id=="end";
    using var main=new Performer(id=="walk"?"proxy_walk_forward":"proxy_stand_still");
    var pupils=new[]{HumanBodyBones.LeftEye,HumanBodyBones.RightEye}.Select(b=>Bone(main.model,b))
      .Where(eye=>eye).Select(eye=>(eye,eye.localRotation)).ToArray();
    using var guest=together||id=="wardrobe"?new Performer("proxy_stand_still","Lapwing"):null;
    if(guest!=null){Swap(guest.model,"Lap_Hair","Lap_HairBrown");Swap(guest.model,"Lap_Under","Lap_UnderSoxBlack");}
    bool portrait=new[]{"shape","expression","eyes","parameters"}.Contains(id);
    bool raised=new[]{"intro","connect","chat","hand","side","camera","end","green"}.Contains(id);
    if(id=="wardrobe"){Swap(main.model,"Lap_Hair","Lap_HairWhite");Swap(main.model,"Lap_Under","Lap_UnderSoxWhite");}
    var prop=id=="vr"?new GameObject("Pick up"):null;
    if(prop){
      actors.Add(prop);
      Put(PrimitiveType.Cylinder,Vector3.down*.068f,new Vector3(.015f,.15f,.015f),Mat("#449960"),prop.transform);
      var petals=Mat("#ff786d");
      for(int i=0;i<5;i++)Put(PrimitiveType.Sphere,Quaternion.Euler(0,i*72,0)*new Vector3(0,.12f,.03f),new Vector3(.079f,.125f,.056f),petals,prop.transform);
    }
    for(int frame=0;frame<frames;frame++){
      if(proof&&frame!=0&&frame!=frames/2&&frame!=frames-1)continue;
      float t=frame/30f,u=(float)frame/(frames-1);
      float wave=raised?1:id=="pose"?Ramp(1.12f,3.45f,t):id=="friends"?Ramp(2.42f,3.38f,t):0;
      float peace=id=="hand"?Ramp(1.28f,1.59f,t):id=="camera"||id=="side"||id=="green"?1:0;
      float waveTime=peace>0||id=="pose"||id=="hand"?.9f:.96f+.21f*Mathf.Sin(t*5.7f);
      float yaw=4*Mathf.Sin(t*1.25f);
      Vector3 at=Vector3.zero;
      float scale=1;
      if(id=="height")scale=1-.27f*(Ramp(.94f,2.15f,t)-Ramp(2.95f,3.33f,t));
      if(id=="walk"){at=new Vector3(-1.44f+u*2.88f,0,0);yaw=78;}
      if(id=="afk")yaw=14;
      if(together){at.x=.27f;yaw=-11;}
      if(id=="wardrobe")yaw=32*Mathf.Sin(u*Mathf.PI*2);
      bool coat=id=="wardrobe"&&t>1.72f;
      main.model.SetActive(!coat);
      var actor=coat?guest:main;
      if(guest!=null)guest.model.SetActive(together||coat);
      if(together){
        guest.Draw(t+.6f,new Vector3(-.37f,0,-.16f),14,0,0);
        guest.Mood("ALL_Happy");
      }
      actor.Draw(t,at,yaw,wave,peace,waveTime,scale,id=="vr"?.2f+.8f*Ramp(.95f,1.32f,t):0);
      float happy=(id=="intro"||id=="end")?.9f:id=="expression"?Ramp(.88f,1.14f,t)-Ramp(2.52f,2.78f,t):id=="side"?Ramp(1.4f,1.75f,t)-Ramp(3.04f,3.25f,t):0;
      float wink=id=="expression"?Ramp(2.52f,2.78f,t):id=="camera"?Ramp(2.62f,2.89f,t):id=="side"?Ramp(3.04f,3.25f,t):id=="hand"?.6f*peace:0;
      actor.Mood("MOUTH_SlightSmile",1-happy-wink);actor.Mood("ALL_Happy",happy);actor.Mood("ALL_Wink",wink);
      if(id=="chat"&&t>1.1f&&t<2.6f)actor.Mood("MOUTH_OpenO",.4f+.35f*Mathf.Sin(t*18));
      if(id=="afk"){
        float sleeping=Ramp(.94f,1.54f,t);
        actor.Mood("EYE_Close",sleeping);
        var head=Bone(actor.model,HumanBodyBones.Head);
        head.rotation=Quaternion.Euler(14*sleeping,0,5*sleeping)*head.rotation;
      }
      if(id!="afk"&&happy+wink<.2f)actor.Mood("EYE_Close",Mathf.Max(0,1-Mathf.Abs(t-2.38f)*9));
      if(id=="shape")SetKey(actor.model,"length",25+72*Ramp(1.14f,3.45f,t));
      if(id=="eyes")foreach(var (eye,neutral) in pupils)
        eye.localRotation=Quaternion.AngleAxis(16*(1-Ramp(1.21f,2.94f,t)),Vector3.up)*neutral;
      if(id=="vr"){
        var grip=Bone(actor.model,HumanBodyBones.RightMiddleProximal);
        prop.transform.position=grip.position+Vector3.forward*.016f;
        prop.transform.rotation=Quaternion.Euler(4,0,-17);prop.SetActive(t>=1.16f);
      }
      float dist=2.61f,h=1.04f,cx=0,pan=(u-.5f)*.56f;
      if(portrait){dist=id=="shape"?.765f:1;h=id=="shape"?1.325f:1.275f;pan*=.36f;}
      if(id=="afk"){dist=1.8f;h=1.28f;}
      if(id=="eyes"){dist=.68f;h=1.315f;pan=0;}
      if(id=="walk"){cx=at.x*.88f+.12f;dist=3.65f;h=.62f;}
      if(id=="height"||id=="wardrobe"){dist=3.7f;h=.59f;}
      if(id=="connect"||id=="pose"||id=="general"||id=="worlds"){dist=3.36f;h=.815f;pan*=2;}
      if(id=="advanced"||id=="chat"){dist=3.31f;h=1.08f;}
      if(id=="vr"){cx=.094f;dist=2.1f;h=1.13f;}
      if(id=="hand"){cx=.32f;dist=1.58f;h=1.39f;pan*=.25f;}
      if(id=="camera"||id=="side"||id=="green"){dist=id!="camera"?2.1f:2.82f-Ramp(1.1f,2.75f,t)*.72f;h=1.21f;cx=.19f;pan*=.2f;}
      if(id=="green"){
        bool key=t>=1.08f&&t<3.37f;
        world.SetActive(!key);
        cam.clearFlags=key?CameraClearFlags.SolidColor:CameraClearFlags.Skybox;
        cam.backgroundColor=Color.green;
      }
      if(id=="orbit"){dist=1.93f;h=1.19f;pan=.85f-1.72f*Ramp(.81f,3.35f,t);}
      if(id=="account"){dist=2.6f;h=.94f;pan*=2.4f;}
      if(id=="worlds")pan=2.2f*(u-.5f);
      if(together){dist=3.04f;h=1.02f;cx=.095f;}
      if(id=="intro"){dist=2.62f-.51f*u;h=1.155f;cx=.133f;}
      if(id=="user"||id=="appearance"){dist=1.62f;h=1.2f;}
      Aim(new Vector3(cx+pan,h+.17f,dist),new Vector3(cx,h,0),34);
      for(int i=0;i<glints.Count;i++)glints[i].localScale=new Vector3(.78f+.76f*Mathf.Sin(t*3.8f+i*36.12f),.004f,.063f);
      if(frame==0)cam.Render();
      cam.Render();RenderTexture.active=cam.targetTexture;
      pixels.ReadPixels(new Rect(0,0,Width,Height),0,0,false);
      RenderTexture.active=null;
      File.WriteAllBytes(Output+id+(proof?"-proof-":"-")+frame.ToString("D4")+".jpg",pixels.EncodeToJPG(96));
    }
  }

  public static void Movie(){
    try{
      Terrace();
      var rt=new RenderTexture(Width,Height,24,RenderTextureFormat.ARGB32,RenderTextureReadWrite.sRGB){antiAliasing=4};
      cam.targetTexture=rt;cam.aspect=(float)Width/Height;
      var image=new Texture2D(Width,Height,TextureFormat.RGB24,false);
      foreach(var row in File.ReadAllLines(Output+"plan")){
        var args=row.Split(' ');
        Debug.Log("VRCQ FILM "+row);
        Sequence(args[0],int.Parse(args[1]),args[2]=="proof",image);
      }
      cam.targetTexture=null;rt.Release();Clear();
      Debug.Log("VRCQ FILM COMPLETE");EditorApplication.Exit(0);
    }catch(Exception e){Debug.LogException(e);EditorApplication.Exit(1);}
  }
}
