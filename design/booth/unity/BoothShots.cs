// Photographs an avatar in a small VRChat-like world for the BOOTH pages.
// See README.md in this folder. Run with: -executeMethod BoothShots.Run
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Animations;
using UnityEngine.Playables;
using UnityEngine.Rendering;

public static class BoothShots {
  const string Avatars="Assets/Lapwing/Prefabs/",Faces="Assets/Lapwing/Animations/",Materials="Assets/Lapwing/Materials/";
  // Without the bolero, whose loose sleeves hide the arms.
  const string Outfit="LapwingWithoutBorello Variant";
  static Camera cam; static Light sun; static GameObject world;
  static readonly List<GameObject> actors=new List<GameObject>();

  public static void Run() {
    try { Directory.CreateDirectory("Shots"); Stage(); Shoot(); Debug.Log("BOOTH DONE"); EditorApplication.Exit(0); }
    catch(Exception e) { Debug.LogException(e); Debug.Log("BOOTH FAILED"); EditorApplication.Exit(1); }
  }

  static Material Mat(string hex,float smooth=.1f,Texture2D map=null,float tile=1) {
    ColorUtility.TryParseHtmlString(hex,out var c);
    var m=new Material(Shader.Find("Standard")){color=c}; m.SetFloat("_Glossiness",smooth);
    if(map){ m.mainTexture=map; m.mainTextureScale=Vector2.one*tile; }
    return m;
  }
  static GameObject Put(PrimitiveType type,Vector3 at,Vector3 size,Material m,Transform parent=null) {
    var o=GameObject.CreatePrimitive(type); o.transform.SetParent(parent??world.transform,false);
    o.transform.localPosition=at; o.transform.localScale=size; o.GetComponent<Renderer>().sharedMaterial=m; return o;
  }
  static void Stage() {
    EditorSceneManager.NewScene(NewSceneSetup.EmptyScene);
    QualitySettings.shadowDistance=40; QualitySettings.shadowResolution=ShadowResolution.VeryHigh; QualitySettings.antiAliasing=8;
    world=new GameObject("World");
    sun=new GameObject("Sun").AddComponent<Light>(); sun.type=LightType.Directional; sun.shadows=LightShadows.Soft; sun.shadowStrength=.6f;
    sun.transform.rotation=Quaternion.Euler(42,-155+360,0);
    var sky=new Material(Shader.Find("Skybox/Procedural")); sky.SetFloat("_AtmosphereThickness",.75f); sky.SetFloat("_Exposure",1.7f); sky.SetFloat("_SunSize",0); sky.SetColor("_GroundColor",new Color(.55f,.66f,.75f));
    RenderSettings.skybox=sky; RenderSettings.ambientMode=AmbientMode.Trilight; Day();
    cam=new GameObject("Camera").AddComponent<Camera>(); cam.nearClipPlane=.05f; cam.farClipPlane=400; cam.allowMSAA=true;
    // Tiled terrace with a low wall, planted trees and hills behind it.
    var tiles=new Texture2D(256,256,TextureFormat.RGB24,true); 
    for(int y=0;y<256;y++)for(int x=0;x<256;x++){ bool gap=x<5||y<5; tiles.SetPixel(x,y,gap?new Color(.70f,.66f,.62f):Color.white); }
    tiles.Apply(); tiles.anisoLevel=16;
    var stone=Mat("#e9dfd2",.15f,tiles,26); var wall=Mat("#f3ece2"); var wood=Mat("#a8764c"); var leaf=Mat("#6fae5c"); var leaf2=Mat("#8cc46a"); var hill=Mat("#7fb489"); var far=Mat("#93b6c9");
    Put(PrimitiveType.Plane,Vector3.zero,new Vector3(2.6f,1,2.6f),stone);
    foreach(var z in new[]{-7f,7f}) { Put(PrimitiveType.Cube,new Vector3(0,.3f,z),new Vector3(22,.6f,.4f),wall); Put(PrimitiveType.Cube,new Vector3(0,.64f,z),new Vector3(22.2f,.08f,.56f),wood); }
    Put(PrimitiveType.Plane,new Vector3(0,-.6f,0),new Vector3(60,1,60),hill);
    var r=new System.Random(4); float R(float a,float b)=>a+(float)r.NextDouble()*(b-a);
    for(int i=0;i<26;i++) {
      var side=i%2==0?-1:1; var at=new Vector3(R(-26,26),-.6f,side*R(9.5f,20)); float s=R(.8f,1.5f);
      Put(PrimitiveType.Cylinder,at+Vector3.up*1.2f*s,new Vector3(.28f,1.2f,.28f)*s,wood);
      for(int k=0;k<5;k++) Put(PrimitiveType.Sphere,at+new Vector3(R(-.8f,.8f),R(2.3f,3.7f),R(-.8f,.8f))*s,Vector3.one*R(1.5f,2.2f)*s,k%2==0?leaf:leaf2);
    }
    for(int i=0;i<14;i++) Put(PrimitiveType.Sphere,new Vector3(-150+i*24,-9,i%2==0?-95:95),new Vector3(70,R(34,56),34),far);
    foreach(var x in new[]{-6.5f,6.5f})foreach(var z in new[]{-6f,6f}) {
      Put(PrimitiveType.Cylinder,new Vector3(x,1.3f,z),new Vector3(.09f,1.3f,.09f),Mat("#39404a")); Put(PrimitiveType.Sphere,new Vector3(x,2.75f,z),Vector3.one*.42f,Glow("#fff1cf",1.1f));
    }
  }
  static Material Glow(string hex,float power) { var m=Mat(hex); ColorUtility.TryParseHtmlString(hex,out var c); m.EnableKeyword("_EMISSION"); m.SetColor("_EmissionColor",c*power); return m; }
  static void Day() {
    sun.color=new Color(1,.965f,.9f); sun.intensity=1.05f; RenderSettings.ambientSkyColor=new Color(.62f,.68f,.78f); RenderSettings.ambientEquatorColor=new Color(.6f,.6f,.62f); RenderSettings.ambientGroundColor=new Color(.5f,.47f,.45f);
    if(cam) cam.clearFlags=CameraClearFlags.Skybox; RenderSettings.fog=false;
  }
  static void Night() {
    sun.color=new Color(.5f,.6f,1); sun.intensity=.32f; RenderSettings.ambientSkyColor=new Color(.14f,.17f,.34f); RenderSettings.ambientEquatorColor=new Color(.12f,.13f,.26f); RenderSettings.ambientGroundColor=new Color(.08f,.08f,.15f);
    cam.clearFlags=CameraClearFlags.SolidColor; cam.backgroundColor=new Color(.055f,.07f,.17f,1);
  }
  static T Find<T>(string name) where T:UnityEngine.Object {
    var path=AssetDatabase.FindAssets(Path.GetFileNameWithoutExtension(name)+" t:"+typeof(T).Name).Select(AssetDatabase.GUIDToAssetPath).FirstOrDefault(p=>Path.GetFileNameWithoutExtension(p)==name);
    if(path==null) throw new Exception("Missing "+name); return AssetDatabase.LoadAssetAtPath<T>(path);
  }

  static GameObject Actor(string clip,float time,Vector3 at,float yaw,string face=null,string hands=null,float size=1,string prefab=Outfit,params (string,float)[] muscles) {
    var o=(GameObject)PrefabUtility.InstantiatePrefab(AssetDatabase.LoadAssetAtPath<GameObject>(Avatars+prefab+".prefab"));
    if(!o) throw new Exception("Missing prefab "+prefab);
    actors.Add(o); var a=o.GetComponent<Animator>(); a.applyRootMotion=false; a.runtimeAnimatorController=null; a.cullingMode=AnimatorCullingMode.AlwaysAnimate;
    foreach(var s in o.GetComponentsInChildren<SkinnedMeshRenderer>(true)) s.updateWhenOffscreen=true;
    // The bag's strap needs physics to hang properly.
    foreach(var s in o.GetComponentsInChildren<Renderer>(true)) if(s.name=="LapBag") s.enabled=false;
    // VRChat's own standing, walking and jumping clips ship with its SDK as proxy_*.
    var g=PlayableGraph.Create(); g.SetTimeUpdateMode(DirectorUpdateMode.Manual);
    var mix=AnimationLayerMixerPlayable.Create(g,2); var body=AnimationClipPlayable.Create(g,Find<AnimationClip>(clip)); body.SetTime(time); body.SetSpeed(0); body.SetApplyFootIK(false); body.SetApplyPlayableIK(false);
    mix.ConnectInput(0,body,0,1);
    if(hands!=null) {
      var h=AnimationClipPlayable.Create(g,Find<AnimationClip>(hands)); h.SetSpeed(0); h.SetApplyFootIK(false); h.SetApplyPlayableIK(false); var mask=new AvatarMask();
      for(var p=AvatarMaskBodyPart.Root;p<AvatarMaskBodyPart.LastBodyPart;p++) mask.SetHumanoidBodyPartActive(p,p==AvatarMaskBodyPart.RightFingers);
      mix.ConnectInput(1,h,0,1); mix.SetLayerMaskFromAvatarMask(1,mask);
    }
    AnimationPlayableOutput.Create(g,"pose",a).SetSourcePlayable(mix); g.Evaluate(0); g.Destroy();
    if(muscles.Length>0) {
      var handler=new HumanPoseHandler(a.avatar,o.transform); var pose=new HumanPose(); handler.GetHumanPose(ref pose);
      foreach(var (name,value) in muscles){ int i=Array.IndexOf(HumanTrait.MuscleName,name); if(i<0) throw new Exception("No muscle "+name); pose.muscles[i]=value; }
      handler.SetHumanPose(ref pose); handler.Dispose();
    }
    if(face!=null) Face(o,face);
    o.transform.SetPositionAndRotation(at,Quaternion.Euler(0,yaw,0)); o.transform.localScale*=size;
    return o;
  }
  static void Face(GameObject o,string face) {
    var clip=AssetDatabase.LoadAssetAtPath<AnimationClip>(Faces+face+".anim"); if(!clip) throw new Exception("Missing face "+face);
    foreach(var b in AnimationUtility.GetCurveBindings(clip)) {
      if(!b.propertyName.StartsWith("blendShape.")) continue;
      var s=o.transform.Find(b.path)?.GetComponent<SkinnedMeshRenderer>(); if(!s) continue;
      int i=s.sharedMesh.GetBlendShapeIndex(b.propertyName.Substring(11)); if(i>=0) s.SetBlendShapeWeight(i,AnimationUtility.GetEditorCurve(clip,b).Evaluate(clip.length));
    }
  }
  static void Swap(GameObject o,string from,string name) {
    var to=AssetDatabase.LoadAssetAtPath<Material>(Materials+name+".mat"); if(!to) throw new Exception("Missing material "+name);
    bool any=false;
    foreach(var r in o.GetComponentsInChildren<Renderer>(true)) r.sharedMaterials=r.sharedMaterials.Select(m=>{ if(!m||m.name!=from&&!(from=="Lap_Under"&&m.name.StartsWith(from))) return m; any=true; return to; }).ToArray();
    if(!any) throw new Exception("No material "+from);
  }
  static Transform Bone(GameObject o,HumanBodyBones b)=>o.GetComponent<Animator>().GetBoneTransform(b);

  // A lantern in the right hand, for the gimmick page.
  static void Lantern(GameObject o,float glow) {
    var hand=Bone(o,HumanBodyBones.RightHand).position; var fingers=Bone(o,HumanBodyBones.RightMiddleProximal);
    if(fingers) hand=Vector3.Lerp(hand,fingers.position,1.15f);
    var root=new GameObject("Lantern"); actors.Add(root); root.transform.position=hand+Vector3.down*.02f; var iron=Mat("#2b2d33",.4f);
    void P(PrimitiveType t,Vector3 at,Vector3 s,Material m){ var x=Put(t,at,s,m,root.transform); x.GetComponent<Renderer>().shadowCastingMode=ShadowCastingMode.Off; }
    P(PrimitiveType.Cylinder,new Vector3(0,-.045f,0),new Vector3(.012f,.045f,.012f),iron); P(PrimitiveType.Cylinder,new Vector3(0,-.10f,0),new Vector3(.13f,.012f,.13f),iron); P(PrimitiveType.Cylinder,new Vector3(0,-.27f,0),new Vector3(.14f,.012f,.14f),iron);
    P(PrimitiveType.Cylinder,new Vector3(0,-.185f,0),new Vector3(.1f,.075f,.1f),glow>0?Glow("#ffd08a",.7f+glow*1.6f):Mat("#8d93a3",.6f));
    for(int i=0;i<4;i++){ var q=Quaternion.Euler(0,45+i*90,0)*Vector3.forward*.058f; P(PrimitiveType.Cylinder,q+Vector3.down*.185f,new Vector3(.01f,.08f,.01f),iron); }
    if(glow<=0) return;
    var l=new GameObject("Light").AddComponent<Light>(); l.transform.SetParent(root.transform,false); l.transform.localPosition=new Vector3(0,-.185f,0)+ (cam.transform.position-root.transform.position).normalized*.22f;
    l.type=LightType.Point; l.color=new Color(1,.78f,.55f); l.range=2+glow*4; l.intensity=.6f+glow*1.0f;
  }

  static void Aim(Vector3 from,Vector3 to,float fov) { cam.transform.position=from; cam.transform.LookAt(to); cam.fieldOfView=fov; }
  static void Snap(string file,int w,int h,bool keep=false) {
    var rt=new RenderTexture(w,h,24,RenderTextureFormat.ARGB32,RenderTextureReadWrite.sRGB){antiAliasing=8}; cam.targetTexture=rt; cam.aspect=(float)w/h; cam.Render(); cam.Render();
    RenderTexture.active=rt; var t=new Texture2D(w,h,TextureFormat.RGBA32,false); t.ReadPixels(new Rect(0,0,w,h),0,0); t.Apply(); File.WriteAllBytes("Shots/"+file+".png",t.EncodeToPNG());
    RenderTexture.active=null; cam.targetTexture=null; UnityEngine.Object.DestroyImmediate(rt); UnityEngine.Object.DestroyImmediate(t); Debug.Log("BOOTH SHOT "+file);
    if(!keep) Clear();
  }
  static void Clear() { foreach(var a in actors) UnityEngine.Object.DestroyImmediate(a); actors.Clear(); }

  static readonly (string,float)[] Hold={("Right Arm Down-Up",-.45f),("Right Arm Front-Back",.45f),("Right Forearm Stretch",.35f)};
  static readonly (string,float)[] Lift={("Right Arm Down-Up",.45f),("Right Arm Front-Back",.35f),("Right Forearm Stretch",.75f)};

  static void Shoot() {
    var o=Vector3.zero; float H=1.3f; // About the avatar's height in metres.
    { var a=Actor("proxy_stand_still",0,o,0); H=Bone(a,HumanBodyBones.Head).position.y; Debug.Log("BOOTH HEAD "+H); Clear(); }
    var mid=Vector3.up*H*.58f; var top=Vector3.up*H*1.08f;

    // Hero for the thumbnail and the connection page.
    Actor("proxy_stand_wave",.9f,o,0,"ALL_Happy"); Aim(new Vector3(-.12f,H*.85f,2.1f),new Vector3(-.12f,H*.76f,0),34); Snap("hero",1208,852);
    Actor("proxy_stand_wave",.9f,o,0,"ALL_Happy");
    Aim(new Vector3(-.12f,H*.8f,2.9f),new Vector3(-.12f,H*.62f,0),34); Snap("hero-tall",696,856);
    // Avatar controls.
    Actor("proxy_walk_forward",.25f,o,62,"MOUTH_SlightSmile"); Aim(new Vector3(0,H*.6f,2.6f),new Vector3(-.25f,H*.56f,0),36); Snap("walk",1072,556);
    Actor("proxy_fall_short",.15f,Vector3.up*.3f,25,"ALL_Happy"); Aim(new Vector3(0,H*.5f,2.9f),new Vector3(.3f,H*.68f,0),38); Snap("jump",1072,556);
    Actor("proxy_afk",1.5f,o,195,"NeutralEyesClose"); Aim(new Vector3(0,H*.75f,2.3f),new Vector3(0,H*.5f,0),34); Snap("afk",1072,556);
    Actor("proxy_stand_still",0,o,8,"MOUTH_OpenO"); Aim(new Vector3(0,H*1.02f,1.15f),top-Vector3.up*.06f,34); Snap("mic",746,700);
    Actor("proxy_stand_wave",.9f,o,0,"ALL_Happy"); Aim(new Vector3(-.12f,H*.95f,1.9f),new Vector3(-.12f,H*.94f,0),34); Snap("chat",746,700);
    Actor("proxy_stand_still",0,new Vector3(-.62f,0,0),12,"MOUTH_SlightSmile",null,.5f); Actor("proxy_stand_still",0,new Vector3(-.1f,0,0),0,"MOUTH_SlightSmile"); Actor("proxy_stand_still",0,new Vector3(.62f,0,0),-10,"MOUTH_SlightSmile",null,1.5f);
    Aim(new Vector3(0,H*.75f,4.1f),new Vector3(0,H*.75f,0),36); Snap("height",746,700);
    // Faces, outfits.
    foreach(var f in new[]{"ALL_Happy","ALL_Wink","ALL_KiraKira","ALL_Angry","ALL_Sad","EYE&BROW_Surprise"}) { Actor("proxy_stand_still",0,o,0,f); Aim(new Vector3(0,H*1.09f,.95f),top-Vector3.up*.06f,38); Snap("face-"+f.Split('_')[1].ToLower(),374,620); }
    // Outfits differ in hair and socks: dark with black (HairBrown looks black), the original, and white with white.
    Aim(new Vector3(0,H*.75f,2.7f),mid,32); int look=0;
    foreach(var (hair,socks) in new[]{("Lap_HairBrown","Lap_UnderSoxBlack"),(null,null),("Lap_HairWhite","Lap_UnderSoxWhite")}) {
      var a=Actor("proxy_stand_still",0,o,0,"MOUTH_SlightSmile"); if(hair!=null){ Swap(a,"Lap_Hair",hair); Swap(a,"Lap_Under",socks); } Snap("wear-"+ ++look,374,972);
    }
    // Runtime ShapeKey: one key at 0 and at 100, seen where it shows.
    foreach(var key in new[]{"length","ribbon_hide","pupilScale"}) foreach(var on in new[]{0,1}) {
      var a=Actor("proxy_stand_still",0,o,0); bool any=false;
      foreach(var r in a.GetComponentsInChildren<SkinnedMeshRenderer>(true)) { int i=r.sharedMesh.GetBlendShapeIndex(key); if(i>=0){ r.SetBlendShapeWeight(i,on*100); any=true; } }
      if(!any) throw new Exception("No shape key "+key);
      if(key=="length") Aim(new Vector3(0,H*1.07f,.8f),new Vector3(0,H*1.055f,0),24);
      else if(key=="ribbon_hide") Aim(new Vector3(-1.3f,H*1.02f,-.8f),new Vector3(0,H*.98f,0),22);
      else Aim(new Vector3(-.0325f,H*1.045f,.8f),new Vector3(-.0325f,H*1.043f-.0065f,0),3.3f);
      Snap("key-"+key+"-"+on,374,572);
    }
    // The camera page. The backdrop and the avatar are also kept apart, to blur one.
    void Pose()=>Actor("proxy_stand_wave",.9f,new Vector3(.1f,0,0),0,"ALL_Wink","proxy_hands_peace");
    Pose(); Aim(new Vector3(-.2f,H*.9f,1.9f),new Vector3(-.1f,H*.84f,0),36); Snap("photo",1920,1080,true);
    Aim(new Vector3(0,H*.9f,2.2f),new Vector3(0,H*.76f,0),36); Snap("photo-square",800,720,true); cam.fieldOfView=14; cam.transform.LookAt(top+new Vector3(.02f,-.03f,0)); Snap("photo-zoom",800,720,true);
    Aim(new Vector3(0,H*.9f,2.2f),new Vector3(0,H*.76f,0),36); world.SetActive(false); cam.clearFlags=CameraClearFlags.SolidColor; cam.backgroundColor=new Color(0,0,0,0); Snap("photo-cut",800,720);
    world.SetActive(true); cam.clearFlags=CameraClearFlags.Skybox; Snap("photo-back",800,720);
    // Gimmicks, at night.
    Night(); int n=0;
    foreach(var (pose,glow) in new[]{(Hold,0f),(Hold,.55f),(Lift,.55f),(Hold,.12f),(Hold,1f)}) { Aim(new Vector3(-.15f,H*.8f,2),new Vector3(-.12f,H*.72f,0),36); var a=Actor("proxy_stand_still",0,o,0,glow>0?"MOUTH_SlightSmile":"Neutral","proxy_hands_fist",1,Outfit,pose); Lantern(a,glow); Snap("lantern-"+ ++n,820,512); }
  }
}
