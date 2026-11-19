"""Read PE resources as data (including ARM64); compare icon payloads to stride.ico."""
import ctypes,struct,json,hashlib,argparse
from pathlib import Path
parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--output-directory',type=Path,default=Path('validation/overhaul-unreleased'));arguments=parser.parse_args()
project=Path.cwd().resolve();output=arguments.output_directory.resolve()
if not output.is_relative_to(project):raise RuntimeError('Keep build verification evidence inside the project workspace')
output.mkdir(parents=True,exist_ok=True)
asset=(project/'stride.ico').read_bytes();reserved,kind,count=struct.unpack_from('<HHH',asset)
if reserved!=0 or kind!=1 or not count:raise RuntimeError('Invalid current ICO')
source={}
for index in range(count):
 width,height,colors,reserved,planes,bits,size,offset=struct.unpack_from('<BBBBHHII',asset,6+index*16);payload=asset[offset:offset+size];source[hashlib.sha256(payload).hexdigest()]={'width':width or 256,'height':height or 256,'bits':bits}
kernel=ctypes.WinDLL('kernel32',use_last_error=True)
kernel.LoadLibraryExW.argtypes=[ctypes.c_wchar_p,ctypes.c_void_p,ctypes.c_uint32];kernel.LoadLibraryExW.restype=ctypes.c_void_p
kernel.FindResourceW.argtypes=[ctypes.c_void_p,ctypes.c_void_p,ctypes.c_void_p];kernel.FindResourceW.restype=ctypes.c_void_p
kernel.LoadResource.argtypes=[ctypes.c_void_p,ctypes.c_void_p];kernel.LoadResource.restype=ctypes.c_void_p
kernel.LockResource.argtypes=[ctypes.c_void_p];kernel.LockResource.restype=ctypes.c_void_p
kernel.SizeofResource.argtypes=[ctypes.c_void_p,ctypes.c_void_p];kernel.SizeofResource.restype=ctypes.c_uint32
kernel.FreeLibrary.argtypes=[ctypes.c_void_p];kernel.FreeLibrary.restype=ctypes.c_int
def resource(module,name,kind):
 found=kernel.FindResourceW(module,ctypes.c_void_p(name),ctypes.c_void_p(kind))
 if not found:raise RuntimeError('Missing PE icon resource')
 size=kernel.SizeofResource(module,found);loaded=kernel.LoadResource(module,found);pointer=kernel.LockResource(loaded)
 if not pointer or not size:raise RuntimeError('Unreadable PE icon resource')
 return ctypes.string_at(pointer,size)
results=[]
for target,expected in [('x86_64-pc-windows-msvc',0x8664),('aarch64-pc-windows-msvc',0xaa64)]:
 path=project/'target'/target/'release/stride-browser.exe';data=path.read_bytes();pe=struct.unpack_from('<I',data,0x3c)[0];machine=struct.unpack_from('<H',data,pe+4)[0]
 if data[pe:pe+4]!=b'PE\0\0' or machine!=expected:raise RuntimeError('Wrong PE architecture: '+str(path))
 module=kernel.LoadLibraryExW(str(path),None,0x22)
 if not module:raise RuntimeError('PE resources cannot be loaded as data: '+str(ctypes.get_last_error()))
 frames=[]
 try:
  group=resource(module,1,14);length=struct.unpack_from('<H',group,4)[0]
  for index in range(length):
   frame_id=struct.unpack_from('<H',group,6+index*14+12)[0];payload=resource(module,frame_id,3);digest=hashlib.sha256(payload).hexdigest()
   if digest not in source:raise RuntimeError('Embedded icon differs from the original concept ICO')
   frames.append(source[digest])
   if payload.startswith(b'\x89PNG') and not (output/'current-icon.png').exists():(output/'current-icon.png').write_bytes(payload)
 finally:kernel.FreeLibrary(module)
 if len(frames)!=count:raise RuntimeError('ICO frame count differs')
 results.append({'target':target,'path':str(path),'machine':hex(machine),'sha256':hashlib.sha256(data).hexdigest(),'bytes':len(data),'iconFramesMatchOriginal':True,'frames':frames})
report={'passed':True,'sourceICO':'stride.ico','sourceICOsha256':hashlib.sha256(asset).hexdigest(),'binaries':results,'scope':'Static PE architecture/icon resource verification; neither binary was launched. Icon artwork was not changed.'}
(output/'build-icons.json').write_text(json.dumps(report,indent=2),encoding='utf-8');print(json.dumps(report,indent=2))
