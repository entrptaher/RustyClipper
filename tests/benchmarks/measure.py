"""Inspect untouched product exports inside the benchmark VM."""
from pathlib import Path
import ctypes as c, ctypes.util, hashlib, json, math, subprocess, sys
lib=c.CDLL(ctypes.util.find_library("webp"))
lib.WebPDecodeRGBA.restype=c.c_void_p
lib.WebPDecodeRGBA.argtypes=[c.c_char_p,c.c_size_t,c.c_void_p,c.c_void_p]
lib.WebPFree.argtypes=[c.c_void_p]

def sha(data):
    return hashlib.sha256(data).hexdigest()

def inspect(path):
    b=path.read_bytes()
    r=dict(bytes=len(b),sha256=sha(b))
    fmt,width,height=subprocess.check_output(['ffprobe','-v','error','-show_entries','stream=codec_name,width,height','-of','csv=p=0',path],text=True).strip().split(',')
    r.update(format=fmt,width=int(width),height=int(height))
    chunks={}
    if fmt=='webp':
        pos=12
        while pos<len(b):
            tag=b[pos:pos+4].decode().strip()
            n=int.from_bytes(b[pos+4:pos+8],'little')
            chunks[tag]=n
            if tag=='VP8':r['vp8_sha256']=sha(b[pos+8:pos+8+n])
            pos+=8+n+(n%2)
        buf=lib.WebPDecodeRGBA(b,len(b),None,None)
        if not buf: raise ValueError(path)
        pixels=c.string_at(buf,int(width)*int(height)*4)
        lib.WebPFree(buf)
    else:
        pos=8
        while pos<len(b):
            n=int.from_bytes(b[pos:pos+4],'big')
            tag=b[pos+4:pos+8].decode()
            chunks[tag]=chunks.get(tag,0)+n
            pos+=12+n
        r.update(depth=b[24],color_type=b[25])
        pixels=subprocess.check_output(['ffmpeg','-nostdin','-loglevel','error','-i',path,'-frames:v','1','-pix_fmt','rgba','-f','rawvideo','-'])
    r.update(chunks=chunks,rgba_sha256=sha(pixels))
    return r,pixels

def measure(root):
    root=Path(root)
    contract=json.loads((root/'validated.json').read_text())
    if not contract['valid'] or contract.get('warnings'):raise ValueError(contract)
    batch={'settings':contract['contract']['settings'],'files':[]}
    for p in sorted((root/'input').glob('*.png')):
        orig,source=inspect(p)
        item={'source':p.name,'input':orig}
        for label,path in [('browser',root/'browser'),('compresso',root/'compresso')]:
            f,=path.rglob(('compressO-' if label=='compresso' else '')+p.stem+'.'+batch['settings']['format'])
            out,pixels=inspect(f)
            assert (out['width'],out['height'])==(orig['width'],orig['height'])
            if pixels!=source:
                assert pixels[3::4]==source[3::4]
                mse=sum((x-y)**2 for x,y in zip(pixels,source))/(len(source)*.75)
                out['rgb_psnr_db']=round(10*math.log10(255**2/mse),3)
            item[label]=out
        batch['files'].append(item)
    return batch
print(json.dumps([measure(p) for p in sys.argv[1:]],indent=2))
