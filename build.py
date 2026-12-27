"""Offline development builds with the installed Violet Agent SDK on Apple Silicon."""
from pathlib import Path
import sys, subprocess, hashlib
work = Path(__file__).resolve().parent
sdk = Path('/Applications/Violet Agent.app/Contents/Resources/violet-runtime')
sys.path.insert(0, str(sdk/'tools'))
import agent_build as ab

# Match the Store's lowercase, prefix-free 12-character package ID.
repo = "violetos-neon-siege-breaker"
package = repo[len("violetos-"):][:12].strip("-_")
app = work/'apps'/package

def run(mode):
    phone = mode in ('phone','preview')
    name = 'breaker' if mode=='preview' else package
    home = work/'.cargo-home'
    if not home.exists():
        registry = ab.tc.find_cargo_home(sdk).resolve()
        subprocess.run(['/bin/cp', '-RHc', registry, home], check=True)
        subprocess.run(['/bin/chmod', '-R', 'u+w', home], check=True)
    cargo, env, arch = ab.environment(work, target_flags=phone)
    args = [cargo, 'test' if mode=='test' else 'build', '--offline']
    if phone:
        assert arch=='aarch64'
        if mode=='preview': args += ['--features','legacy-preview']
        target = ab.build_initfs.ARCHES[arch]['target']
        env['CARGO_ENCODED_RUSTFLAGS'] += '\x1f--remap-path-prefix='+str(work)+'=/violet-workspace'
        args += ['--profile','agent','--target',target]
    else:
        args += ['--release']
        env["CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER"]="/usr/bin/clang"
        env["SDKROOT"]=subprocess.check_output(["xcrun","--sdk","macosx","--show-sdk-path"],text=True).strip()
        if mode=='test': args += sys.argv[2:]
    subprocess.run(args, cwd=work, env=env, check=True)
    if not phone: return
    code = (work/'target'/target/'agent'/package).read_bytes()
    ab.elf_check.check({name:code}, allow_fixed=ab.elf_check.fixed_allowed(), arch=arch)
    code = ab.with_manifest(app,code)
    assert len(code)<8*1024*1024 and b'/Users/' not in code
    out = work/'dist'/f'{name}-aarch64.elf'
    out.parent.mkdir(exist_ok=True)
    out.write_bytes(code)
    print(out,len(code),hashlib.sha256(code).hexdigest())

if __name__=='__main__':
    mode = sys.argv[1] if len(sys.argv)>1 else 'phone'
    if mode not in ('phone','preview','test','host'): raise SystemExit('choose phone, preview, test or host')
    run(mode)
