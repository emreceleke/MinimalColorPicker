"""Add the upstream ICO to the Windows executable before packaging."""
import ctypes as c
from pathlib import Path
from struct import pack, unpack_from
from ctypes import wintypes as w

dll = c.WinDLL("kernel32", use_last_error=True)
begin = dll.BeginUpdateResourceW
begin.argtypes = [w.LPCWSTR,w.BOOL]
begin.restype = w.HANDLE
update = dll.UpdateResourceW
update.argtypes = [w.HANDLE,c.c_void_p,c.c_void_p,w.WORD,c.c_void_p,w.DWORD]
end = dll.EndUpdateResourceW
end.argtypes = [w.HANDLE,w.BOOL]
ico = Path("logo.ico").read_bytes()
group = ico[:6]
h = begin(r"target\release\MinimalColorPicker.exe", False)
if not h:
    raise c.WinError(c.get_last_error())
def put(kind, index, data):
    if not update(h,kind,index,0,data,len(data)):
        raise c.WinError(c.get_last_error())
try:
    for i in range(unpack_from("<H",ico,4)[0]):
        pos = 6 + i*16
        length, start = unpack_from("<II",ico,pos+8)
        put(3,i+1,ico[start:start+length])
        group += ico[pos:pos+12] + pack("<H",i+1)
    put(14,1,group)
except Exception:
    end(h,True)
    raise
if not end(h,False):
    raise c.WinError(c.get_last_error())
