import struct,zlib,sys
def h40(s): return zlib.crc32(s.encode())|len(s)<<32
def parse(b,labels={}):
    hs,rs=struct.unpack_from('<II',b,8)
    H=[struct.unpack_from('<Q',b,16+8*i)[0] for i in range(hs//8)]
    R=16+hs; P=R+rs
    def nm(x): return labels.get(x,hex(x))
    def node(o):
        t=b[o]
        if t==1: return bool(b[o+1])
        if t in(2,3): return struct.unpack_from('<'+'bB'[t-2],b,o+1)[0]
        if t in(4,5): return struct.unpack_from('<'+'hH'[t-4],b,o+1)[0]
        if t in(6,7): return struct.unpack_from('<'+'iI'[t-6],b,o+1)[0]
        if t==8: return struct.unpack_from('<f',b,o+1)[0]
        if t==9: return ('H',nm(H[struct.unpack_from('<I',b,o+1)[0]]))
        if t==10:
            r=R+struct.unpack_from('<I',b,o+1)[0]; return b[r:b.index(b'\0',r)].decode()
        if t==11:
            n,=struct.unpack_from('<I',b,o+1); return [node(o+struct.unpack_from('<I',b,o+5+4*i)[0]) for i in range(n)]
        if t==12:
            n,ro=struct.unpack_from('<II',b,o+1); d={}
            for i in range(n):
                hi,off=struct.unpack_from('<iI',b,R+ro+8*i); d[nm(H[hi])]=node(o+off)
            return d
        raise Exception(t)
    return node(P),H
if __name__=='__main__':
    import json
    lab={h40(s):s for s in open(sys.argv[2]).read().split()} if len(sys.argv)>2 else {}
    t,H=parse(open(sys.argv[1],'rb').read(),lab)
    print(json.dumps(t,indent=1,default=str)[:6000])
