// Captures the real Unity editor with an avatar selected, for the VRCQ for Unity
// page. See docs/booth.md. Run without -batchmode: -executeMethod BoothEditor.Run
using System;
using System.IO;
using System.Runtime.InteropServices;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

public static class BoothEditor {
  [StructLayout(LayoutKind.Sequential)] struct Rect4 { public int left,top,right,bottom; }
  [StructLayout(LayoutKind.Sequential)] struct Header { public uint size; public int width,height; public ushort planes,bits; public uint compression,image; public int x,y; public uint used,important; }
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr window,out Rect4 rect);
  [DllImport("user32")] static extern bool ShowWindow(IntPtr window,int command);
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr window,IntPtr after,int x,int y,int width,int height,uint flags);
  [DllImport("user32")] static extern bool PrintWindow(IntPtr window,IntPtr target,uint flags);
  [DllImport("user32")] static extern IntPtr GetDC(IntPtr window);
  [DllImport("user32")] static extern int ReleaseDC(IntPtr window,IntPtr dc);
  [DllImport("gdi32")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
  [DllImport("gdi32")] static extern IntPtr CreateCompatibleBitmap(IntPtr dc,int width,int height);
  [DllImport("gdi32")] static extern IntPtr SelectObject(IntPtr dc,IntPtr item);
  [DllImport("gdi32")] static extern bool DeleteObject(IntPtr item);
  [DllImport("gdi32")] static extern bool DeleteDC(IntPtr dc);
  [DllImport("gdi32")] static extern int GetDIBits(IntPtr dc,IntPtr bitmap,uint start,uint lines,byte[] output,ref Header header,uint usage);

  static int step; static double due; static GameObject avatar;
  static IntPtr Window=>System.Diagnostics.Process.GetCurrentProcess().MainWindowHandle;

  public static void Run() { due=EditorApplication.timeSinceStartup+3; EditorApplication.update+=Tick; }

  static void Tick() {
    if(EditorApplication.timeSinceStartup<due) return;
    due=EditorApplication.timeSinceStartup+3;
    try {
      switch(step++) {
        case 0: EditorUtility.LoadWindowLayout(EditorApplication.applicationContentsPath+"/Resources/Layouts/Tall.wlt"); break;
        // Without bringing the window to the front.
        case 1: ShowWindow(Window,4); SetWindowPos(Window,IntPtr.Zero,60,60,1180,560,0x14); break;
        case 2:
          EditorSceneManager.NewScene(NewSceneSetup.DefaultGameObjects);
          avatar=(GameObject)PrefabUtility.InstantiatePrefab(AssetDatabase.LoadAssetAtPath<GameObject>("Assets/Lapwing/Prefabs/LapwingWithoutBorello Variant.prefab"));
          avatar.name="MyAvatar"; Selection.activeGameObject=avatar;
          var view=SceneView.lastActiveSceneView; view.drawGizmos=false; view.showGrid=false; Tools.hidden=true;
          view.LookAtDirect(avatar.transform.position+Vector3.up*.7f,Quaternion.Euler(4,170,0),.74f); break;
        case 3:
          EditorGUIUtility.PingObject(AssetDatabase.LoadAssetAtPath<UnityEngine.Object>("Packages/dev.vrcq.unity/package.json"));
          typeof(Editor).Assembly.GetType("UnityEditor.LogEntries").GetMethod("Clear").Invoke(null,null);
          UnityEditorInternal.InternalEditorUtility.RepaintAllViews(); break;
        case 4: Capture("Shots/editor.png"); Debug.Log("BOOTH EDITOR DONE"); EditorApplication.Exit(0); break;
      }
    } catch(Exception e) { Debug.LogException(e); Debug.Log("BOOTH EDITOR FAILED"); EditorApplication.Exit(1); }
  }

  static void Capture(string file) {
    GetWindowRect(Window,out var r); int w=r.right-r.left,h=r.bottom-r.top;
    IntPtr screen=GetDC(IntPtr.Zero),dc=CreateCompatibleDC(screen),bitmap=CreateCompatibleBitmap(screen,w,h),old=SelectObject(dc,bitmap);
    PrintWindow(Window,dc,2); SelectObject(dc,old);
    var header=new Header{size=40,width=w,height=h,planes=1,bits=32}; var pixels=new byte[w*h*4];
    GetDIBits(dc,bitmap,0,(uint)h,pixels,ref header,0);
    DeleteObject(bitmap); DeleteDC(dc); ReleaseDC(IntPtr.Zero,screen);
    for(int i=3;i<pixels.Length;i+=4) pixels[i]=255;
    var image=new Texture2D(w,h,TextureFormat.BGRA32,false); image.LoadRawTextureData(pixels); image.Apply();
    Directory.CreateDirectory("Shots"); File.WriteAllBytes(file,image.EncodeToPNG());
  }
}
