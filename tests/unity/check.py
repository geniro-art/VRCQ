"""Compile the optional bridge against local Unity/SDK DLLs. No Unity launch or project edits."""
from pathlib import Path
from tempfile import TemporaryDirectory
from argparse import ArgumentParser
import json
import os
import shutil
import subprocess

vrcq = Path(__file__).resolve().parents[2]
bridge = vrcq / 'unity'
out = vrcq / 'build' / 'vrcq-unity-test'
out.mkdir(parents=True, exist_ok=True)
parser = ArgumentParser(description=__doc__)
parser.add_argument('--data', type=Path, help='Unity Editor/Data')
parser.add_argument('--project', type=Path, help='Read-only VRC SDK avatar project with Library')
args = parser.parse_args()
if bool(args.data) != bool(args.project):
    parser.error('specify --data and --project together')
dotnet = shutil.which('dotnet')
assert dotnet, 'requires .NET SDK'
env = {**os.environ, 'DOTNET_CLI_HOME': str(out), 'DOTNET_CLI_TELEMETRY_OPTOUT': '1'}
sdks = subprocess.check_output([dotnet, '--list-sdks'], text=True, env=env).splitlines()
version, directory = sdks[-1].rstrip(']').split(' [')
sdk = Path(directory) / version
compiler = [dotnet, sdk / 'Roslyn/bincore/csc.dll', '-nologo', '-nostdlib', '-langversion:9.0',
            '-define:UNITY_EDITOR,UNITY_EDITOR_WIN', '-warnaserror']


def compile_cs(name, refs, sources, *, exe=False):
    target = out / (name + '.dll')
    subprocess.run([*compiler, '-target:exe' if exe else '-target:library', '-out:' + str(target),
                    *('-r:' + str(dll) for dll in refs), *sources], check=True, env=env)
    return target


if args.data:
    managed = args.data / 'Managed' / 'UnityEngine'
    api = args.data / 'UnityReferenceAssemblies' / 'unity-4.8-api'
    base = [api / f'{name}.dll' for name in ('mscorlib', 'System', 'System.Core', 'Facades/netstandard')]
    base += [managed / 'UnityEngine.CoreModule.dll']
    plugins = [args.project / 'Packages' / f'com.vrchat.{package}' / 'Runtime/VRCSDK/Plugins'
               for package in ('base', 'avatars')]
    plugins += list((args.project / 'Library/PackageCache').glob('com.unity.nuget.newtonsoft-json@*/Runtime'))
    for name in ('VRCQ', 'VRCQ.Editor'):
        folder = bridge if name == 'VRCQ' else bridge / 'Editor'
        asm = json.loads((folder / f'{name}.asmdef').read_text())
        refs = list(base)
        if name.endswith('.Editor'):
            refs += [managed / 'UnityEngine.IMGUIModule.dll', managed / 'UnityEditor.CoreModule.dll',
                     managed / 'UnityEngine.AnimationModule.dll']
        for dll in asm['precompiledReferences']:
            refs.append(next(d / dll for d in plugins if (d / dll).is_file()))
        for dep in asm.get('references', ()):
            refs.append((out if dep == 'VRCQ' else args.project / 'Library/ScriptAssemblies') / (dep + '.dll'))
        compile_cs(name, refs, sorted(folder.glob('*.cs')))
        print('PASS', name, 'with Unity + SDK references', flush=True)

# Run the event sequence outside Unity, with a temporary local app data path.
major = int(version.split('.')[0])
runtime = f'net{major}.0'
refs = sdk.parents[1] / 'packs/Microsoft.NETCore.App.Ref'
api = next(refs.glob(f'{major}.*/ref/{runtime}'))
shutil.copyfile(sdk / 'Newtonsoft.Json.dll', out / 'Newtonsoft.Json.dll')
# Newtonsoft shipped in the installed SDK may target an older .NET runtime.
compiler.append("-nowarn:1701")
test = compile_cs('Simulator', [*api.glob('*.dll'), out / 'Newtonsoft.Json.dll'],
                  [bridge / 'VRCQManifest.cs', bridge / 'Editor/VRCQBundle.cs', bridge / 'Editor/VRCQUpload.cs',
                   Path(__file__).with_name('Simulator.cs')], exe=True)
test.with_suffix('.runtimeconfig.json').write_text(json.dumps({
    'runtimeOptions': {'tfm': runtime, 'framework': {'name': 'Microsoft.NETCore.App', 'version': f'{major}.0.0'}}
}))
sample = vrcq / 'examples/Unity/VRCQ Emotes.prefab'
assert 'm_Script:' not in sample.read_text() and 'm_TagString: EditorOnly' in sample.read_text()
with TemporaryDirectory(dir=out) as fake:
    subprocess.run([dotnet, test, fake, sample.with_suffix('.vrcq.json'),
                    vrcq / 'examples/Longrun.vrcq.json'], env=env, check=True)
