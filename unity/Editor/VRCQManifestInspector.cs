#if UNITY_EDITOR_WIN
using System;
using System.IO;
using System.Linq;
using System.Text;
using UnityEditor;
using UnityEngine;
using VRC.SDK3.Avatars.Components;
using VRC.SDK3.Avatars.ScriptableObjects;

namespace VRCQ.Editor
{
    [CustomEditor(typeof(VRCQManifest))]
    internal sealed class VRCQManifestInspector : UnityEditor.Editor
    {
        public override void OnInspectorGUI()
        {
            DrawDefaultInspector();
            var marker = (VRCQManifest)target;
            var avatar = marker.GetComponentInParent<VRCAvatarDescriptor>(true);
            var choices = avatar?.expressionParameters?.parameters?
                .Where(p => p != null && !string.IsNullOrWhiteSpace(p.name))
                .Where(p => !marker.controls.Any(c => c.parameter == p.name)).ToArray();
            if (choices != null && choices.Length > 0 && GUILayout.Button("Add from avatar parameters…"))
            {
                var menu = new GenericMenu();
                foreach (var p in choices)
                    menu.AddItem(new GUIContent(p.name), false, () => Add(marker, p));
                menu.ShowAsContext();
            }
            if (marker.controls.Length == 0)
            {
                EditorGUILayout.HelpBox("Add controls or assign manifest files. For distribution, save a companion file and remove this component.", MessageType.Info);
                return;
            }
            try
            {
                var data = VRCQUpload.FromInspector(marker);
                new VRCQBundle(null).Add(data);
                string prefab = PrefabUtility.GetPrefabAssetPathOfNearestInstanceRoot(marker.gameObject);
                if (string.IsNullOrEmpty(prefab)) prefab = AssetDatabase.GetAssetPath(marker.gameObject);
                if (prefab.StartsWith("Assets/", StringComparison.Ordinal) &&
                    prefab.EndsWith(".prefab", StringComparison.OrdinalIgnoreCase) &&
                    GUILayout.Button("Save controls beside prefab…"))
                {
                    string path = Path.ChangeExtension(prefab, ".vrcq.json");
                    if (EditorUtility.DisplayDialog("VRCQ", "Save these controls to " + path +
                        "? This replaces any existing file there. Linked manifest files are separate.",
                        "Save", "Cancel"))
                    {
                        File.WriteAllText(path, data.ToString(), new UTF8Encoding(false));
                        AssetDatabase.ImportAsset(path);
                        EditorGUIUtility.PingObject(AssetDatabase.LoadAssetAtPath<TextAsset>(path));
                    }
                }
                EditorGUILayout.HelpBox("For a script-free prefab, ship the companion file and leave this component off the distributed prefab.", MessageType.Info);
            }
            catch (Exception e) { EditorGUILayout.HelpBox(e.Message, MessageType.Warning); }
        }

        private static void Add(VRCQManifest marker, VRCExpressionParameters.Parameter parameter)
        {
            var control = new VRCQManifest.Control { parameter = parameter.name };
            switch (parameter.valueType)
            {
                case VRCExpressionParameters.ValueType.Int:
                    control.kind = VRCQManifest.Kind.Int;
                    control.max = 255;
                    break;
                case VRCExpressionParameters.ValueType.Float:
                    control.kind = VRCQManifest.Kind.Float;
                    control.min = -1;
                    break;
            }
            Undo.RecordObject(marker, "Add VRCQ control");
            marker.controls = marker.controls.Append(control).ToArray();
            PrefabUtility.RecordPrefabInstancePropertyModifications(marker);
        }
    }
}
#endif
