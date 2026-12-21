#if UNITY_EDITOR_WIN
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;
using Newtonsoft.Json.Linq;
using UnityEditor;
using UnityEditor.Animations;
using UnityEngine;
using VRC.SDK3.Avatars.Components;
using VRC.SDK3.Avatars.ScriptableObjects;
using VRC.SDKBase;

namespace VRCQ.Editor
{
    // Import only on explicit editor action. Never watch a folder for executable
    // content or edit the controller/parameters shared by the original avatar.
    internal static class VRCQAnimation
    {
        const string Samples = "Packages/com.vrchat.avatars/Samples/AV3 Demo Assets/";

        [MenuItem("Geniro/longrun/VRCQ/Import animation on selected avatar")]
        static void Import()
        {
            var avatar = Selection.activeGameObject?.GetComponent<VRCAvatarDescriptor>();
            if (!avatar || !avatar.gameObject.scene.IsValid())
            {
                EditorUtility.DisplayDialog("VRCQ", "Select the avatar root in the scene.", "OK");
                return;
            }
            string directory = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "VRCQ", "Animations");
            string path = EditorUtility.OpenFilePanel("VRCQ animation", directory, "json");
            if (string.IsNullOrEmpty(path)) return;
            try
            {
                Check(new FileInfo(path).Length <= 524288, "File too large");
                Install(avatar, JObject.Parse(File.ReadAllText(path)));
            }
            catch (Exception e) { EditorUtility.DisplayDialog("VRCQ", e.Message, "OK"); }
        }

        static void Check(bool ok, string error)
        {
            if (!ok) throw new InvalidDataException(error);
        }

        static void Install(VRCAvatarDescriptor avatar, JObject recipe)
        {
            string name = (string)recipe["name"];
            string kind = (string)recipe["kind"];
            Check((int?)recipe["version"] == 1 && Regex.IsMatch(name ?? "", @"\A[A-Za-z0-9_]{1,40}\z")
                && (kind == "muscle" || kind == "blendshape"), "Invalid VRCQ animation");
            bool muscle = kind == "muscle";
            string key = "VRCQ_" + name;
            var type = muscle ? VRCAvatarDescriptor.AnimLayerType.Action : VRCAvatarDescriptor.AnimLayerType.FX;
            var layers = avatar.baseAnimationLayers.ToArray();
            int index = Array.FindIndex(layers, l => l.type == type);
            Check(index >= 0, "Initialize playable layers on this avatar first.");
            var layer = layers[index];
            bool useDefault = !avatar.customizeAnimationLayers || layer.isDefault;
            var original = layer.animatorController as AnimatorController;
            Check(useDefault || original || !layer.animatorController, "Animator overrides require a separate controller.");
            string source = useDefault ? Samples + "Animation/Controllers/vrc_AvatarV3" +
                (muscle ? "Action" : "Face") + "Layer.controller" : AssetDatabase.GetAssetPath(original);
            var parameters = avatar.expressionParameters ? avatar.expressionParameters :
                AssetDatabase.LoadAssetAtPath<VRCExpressionParameters>(Samples + "Expressions Menu/DefaultExpressionParameters.asset");
            Check(parameters && parameters.parameters != null, "Missing Expression Parameters");
            Check(!parameters.parameters.Any(p => p.name == key) &&
                (useDefault || !original || !original.parameters.Any(p => p.name == key)), "Parameter already exists. Use another name.");
            var clip = new AnimationClip { name = key, frameRate = 60 };
            var reset = new AnimationClip { name = key + " Reset", frameRate = 60 };
            var curves = recipe["curves"] as JArray;
            Check(curves != null && curves.Count > 0 && curves.Count <= 96, "Invalid curves");
            var properties = new HashSet<string>();
            foreach (var c in curves)
            {
                string property = (string)c["property"];
                string path = (string)c["path"] ?? "";
                Check(!string.IsNullOrWhiteSpace(property) && !property.Contains("/") &&
                    !path.Contains("..") && !path.StartsWith("/") && properties.Add(path + "/" + property), "Invalid curve binding");
                if (muscle)
                {
                    Check(avatar.GetComponent<Animator>()?.isHuman == true && path == "" &&
                        HumanTrait.MuscleName.Contains(property), "Unknown humanoid muscle " + property);
                }
                else
                {
                    var target = path == "" ? avatar.transform : avatar.transform.Find(path);
                    var mesh = target ? target.GetComponent<SkinnedMeshRenderer>()?.sharedMesh : null;
                    Check(mesh && mesh.GetBlendShapeIndex(property) >= 0, "Missing blend shape " + path + "/" + property);
                    property = "blendShape." + property;
                }
                var keys = c["keys"] as JArray;
                Check(keys != null && keys.Count >= 2 && keys.Count <= 256, "Invalid key count");
                var frames = new List<Keyframe>();
                foreach (var k in keys)
                {
                    int ms = (int)k["at_ms"];
                    float value = (float)k["value"];
                    Check(ms <= 3600000 && (frames.Count == 0 ? ms == 0 : ms / 1000f > frames.Last().time) &&
                        (muscle ? value >= -1 && value <= 1 : value >= 0 && value <= 100), "Invalid time or value");
                    frames.Add(new Keyframe(ms / 1000f, value));
                }
                var binding = EditorCurveBinding.FloatCurve(path, muscle ? typeof(Animator) : typeof(SkinnedMeshRenderer), property);
                AnimationUtility.SetEditorCurve(clip, binding, new AnimationCurve(frames.ToArray()));
                AnimationUtility.SetEditorCurve(reset, binding, AnimationCurve.Constant(0, 0.1f, frames[0].value));
            }
            string folder = AssetDatabase.GenerateUniqueAssetPath("Assets/" + key);
            Check(!string.IsNullOrEmpty(AssetDatabase.CreateFolder("Assets", Path.GetFileName(folder))), "Cannot create animation folder");
            string controllerPath = folder + "/" + key + ".controller";
            AnimatorController controller;
            if (string.IsNullOrEmpty(source))
                controller = AnimatorController.CreateAnimatorControllerAtPath(controllerPath);
            else
            {
                Check(AssetDatabase.CopyAsset(source, controllerPath), "Cannot copy the current controller");
                controller = AssetDatabase.LoadAssetAtPath<AnimatorController>(controllerPath);
            }
            AssetDatabase.CreateAsset(clip, folder + "/" + key + ".anim");
            AssetDatabase.CreateAsset(reset, folder + "/Reset.anim");
            controller.AddParameter(key, AnimatorControllerParameterType.Bool);
            controller.AddLayer(key);
            var newLayers = controller.layers;
            var added = newLayers.Last();
            added.defaultWeight = 1;
            controller.layers = newLayers;
            var machine = added.stateMachine;
            var idle = machine.AddState("Idle");
            var play = machine.AddState(key);
            var release = machine.AddState("Release");
            idle.writeDefaultValues = play.writeDefaultValues = release.writeDefaultValues = false;
            machine.defaultState = idle;
            play.motion = clip;
            release.motion = reset;
            Transition(idle, play, key, true);
            Transition(play, release, key, false);
            var exit = release.AddTransition(idle);
            exit.hasExitTime = true;
            exit.exitTime = 1;
            exit.duration = 0;
            if (muscle)
            {
                ActionWeight(play, true, properties);
                ActionWeight(release, false, properties);
            }
            var copy = UnityEngine.Object.Instantiate(parameters);
            copy.parameters = copy.parameters.Concat(new[] {
                new VRCExpressionParameters.Parameter { name = key, valueType = VRCExpressionParameters.ValueType.Bool,
                    saved = false, networkSynced = false, defaultValue = 0 }
            }).ToArray();
            AssetDatabase.CreateAsset(copy, folder + "/Parameters.asset");
            EditorUtility.SetDirty(controller);
            AssetDatabase.SaveAssetIfDirty(controller);
            Undo.RecordObject(avatar, "Install VRCQ animation");
            layer.isDefault = false;
            layer.animatorController = controller;
            layers[index] = layer;
            avatar.baseAnimationLayers = layers;
            avatar.customizeAnimationLayers = true;
            avatar.customExpressions = true;
            avatar.expressionParameters = copy;
            PrefabUtility.RecordPrefabInstancePropertyModifications(avatar);
            EditorUtility.SetDirty(avatar);
            EditorGUIUtility.PingObject(clip);
            Debug.Log("VRCQ animation installed on " + avatar.name + ". Test " + key + " before uploading.", avatar);
        }

        static void Transition(AnimatorState from, AnimatorState to, string key, bool active)
        {
            var t = from.AddTransition(to);
            t.hasExitTime = false;
            t.duration = 0;
            t.AddCondition(active ? AnimatorConditionMode.If : AnimatorConditionMode.IfNot, 0, key);
        }

        static void ActionWeight(AnimatorState state, bool active, HashSet<string> properties)
        {
            var weight = state.AddStateMachineBehaviour<VRCPlayableLayerControl>();
            weight.layer = VRC_PlayableLayerControl.BlendableLayer.Action;
            weight.goalWeight = active ? 1 : 0;
            weight.blendDuration = 0.08f;
            var drive = state.AddStateMachineBehaviour<VRCAnimatorTrackingControl>();
            var mode = active ? VRC_AnimatorTrackingControl.TrackingType.Animation : VRC_AnimatorTrackingControl.TrackingType.Tracking;
            bool Uses(string part) => properties.Any(p => p.Contains(part));
            if (Uses("Head") || Uses("Neck") || Uses("Spine") || Uses("Chest")) drive.trackingHead = mode;
            if (Uses("Left Arm") || Uses("Left Forearm") || Uses("Left Hand")) drive.trackingLeftHand = mode;
            if (Uses("Right Arm") || Uses("Right Forearm") || Uses("Right Hand")) drive.trackingRightHand = mode;
            if (Uses("Left Upper Leg") || Uses("Left Lower Leg") || Uses("Left Foot")) drive.trackingLeftFoot = mode;
            if (Uses("Right Upper Leg") || Uses("Right Lower Leg") || Uses("Right Foot")) drive.trackingRightFoot = mode;
        }
    }
}
#endif
