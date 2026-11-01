# Generates error_cases input (cases_in.txt) from the KmDump.java APK dump (oreo_km.txt);
# then: java -cp "<jadx lib jars>:." KmDump cases cases_in.txt error_cases.txt
import re, random
text = open('oreo_km.txt', encoding='utf-8').read()
blocks = re.findall(r'^CLASS .*?^END\n', text, re.S | re.M)
def kind(b): return re.search(r'^kind=(\w+)', b, re.M).group(1)
def unesc(s):
    out=[]; i=0
    while i < len(s):
        if s[i]=='\\': out.append(int(s[i+2:i+6],16)); i+=6
        else: out.append(ord(s[i])); i+=1
    return out
def esc_units(u):
    return ''.join(chr(c) if 0x20<=c<0x7f and c!=0x5c else '\\u%04x'%c for c in u)
def fields(b):
    d = {'d1':[], 'd2':[]}
    for line in b.splitlines():
        if line.startswith('LENIENT'): break
        k, _, v = line.partition(' ')
        if k in ('d1','d2'): d[k].append(v)
        elif k != 'CLASS': d[k]=v
    return d
def pick(pred, maxlen):
    c = [b for b in blocks if pred(b) and len(b) < maxlen]
    c.sort(key=len)
    return c[len(c)//2]
cls = pick(lambda b: kind(b)=='Class' and b.count('\nfun ')>=2 and b.count('\nprop ')>=2 and 'sig=\\N' not in b, 3200)
data_cls = pick(lambda b: kind(b)=='Class' and 'isData=true' in b, 5000)
ff = pick(lambda b: kind(b)=='FileFacade', 4000)
syn = pick(lambda b: kind(b)=='SyntheticClass' and '\nd1 ' in b, 3000)
def d1bytes(f):
    u = []
    for s in f['d1']: u += unesc(s)
    assert u[0] == 0
    return u[1:]
def utf8_d1(bs):
    return [esc_units([0] + list(bs))]
def enc8to7(data):
    n = len(data); rl = (n*8+6)//7; res=[0]*rl; bi=0; bit=0
    for i in range(rl-1):
        if bit==0: res[i]=data[bi]&0x7f; bit=7; continue
        fp = data[bi] >> bit; nb=(bit+7)&7; bi+=1
        sp = (data[bi] & ((1<<nb)-1)) << (8-bit); res[i]=(fp+sp)&0xff; bit=nb
    if rl>0: res[rl-1]=(data[bi]>>bit)&0xff
    return [esc_units([0xffff]+[(b+1)&0x7f for b in res])]
def enc8to7_split(data, at):
    u = unesc(enc8to7(data)[0])
    return [esc_units(u[:at]), esc_units(u[at:])]
cases=[]
def case(name, base, **over):
    f = dict(fields(base)); f.update(over)
    lines=['CASE '+name]
    for k in ('k','mv','xi','xs','pn'):
        if k in f: lines.append(k+' '+f[k])
    if f['d1']=='EMPTY': lines.append('d1empty')
    else:
        for s in f['d1']: lines.append('d1 '+s)
    if f['d2']=='EMPTY': lines.append('d2empty')
    else:
        for s in f['d2']: lines.append('d2 '+s)
    lines.append('END')
    cases.append('\n'.join(lines)+'\n')
case('base class', cls)
case('base data class', data_cls)
case('base file facade', ff)
case('base synthetic', syn)
for mv in ['[]','\\N','[1, 0, 0]','[1]','[2, 5, 0]','[2, 4, 0]','[2, 4, 1]','[3, 0, 0]','[2, 1]','[2, -1, 0]','[-1, 5]','[1, 3, 0]','[1, 4, 0]','[0, 9, 9]','[1, 1]','[2, 3, 0, 7, -1, 4]','['+', '.join(['1']*1025)+']']:
    case('mv '+mv[:40], cls, mv=mv)
case('mv strict semantics 2.4', cls, mv='[2, 4, 0]', xi=str(int(fields(cls).get('xi','0') if fields(cls).get('xi','\\N')!='\\N' else 0) | 8))
case('mv strict semantics 2.3', cls, mv='[2, 3, 0]', xi='8')
case('d1 empty class', cls, d1='EMPTY')
case('d1 empty file facade', ff, d1='EMPTY')
case('d1 empty synthetic', syn, d1='EMPTY')
case('d1 empty synthetic short mv', syn, d1='EMPTY', mv='[2]')
case('kind 4', cls, k='4')
case('kind 4 short mv', cls, k='4', mv='[2, 0]')
case('kind 99', cls, k='99')
case('kind 99 short mv', cls, k='99', mv='[1, 9]')
case('kind 0', cls, k='0')
case('kind absent', cls, k='\\N')
case('class as package', cls, k='2')
case('class as part', cls, k='5', xs='Foo')
case('class as lambda', cls, k='3')
case('package as class', ff, k='1')
case('d1 utf8 marker only', cls, d1=[esc_units([0])])
case('d1 empty string', cls, d1=[''])
case('d2 empty', cls, d2='EMPTY')
f = fields(cls); case('d2 half', cls, d2=f['d2'][:len(f['d2'])//2])
bs = d1bytes(fields(cls))
case('8to7 re-encoded', cls, d1=enc8to7(bs))
case('8to7 re-encoded data', data_cls, d1=enc8to7(d1bytes(fields(data_cls))))
case('8to7 re-encoded split', cls, d1=enc8to7_split(bs, 30))
for cut in [1, 2, 3, 5, 10, len(bs)//3, len(bs)//2, len(bs)-3, len(bs)-1]:
    case('truncated %d' % cut, cls, d1=utf8_d1(bs[:cut]))
for suffix, nm in [([0x0c],'end group'),([0x00],'zero tag'),([0x07],'wire type 7'),([0x0e],'wire type 6'),([0x08],'varint eof'),([0x0a, 0x05, 0x01],'short ld'),([0x0a, 0xff,0xff,0xff,0xff,0x0f],'negative ld'),([0x08]+[0xff]*10+[0x01],'malformed varint'),([0x13,0x08,0x01,0x14],'group ok'),([0x13,0x08,0x01,0x1c],'group bad end'),([0xa0, 0x1f, 0x05],'version req id 5'), ([0x48, 0x07], 'fn wire'), ([0x82,0x06,0x02,0x08,0x01], 'class local var missing name'),([0x80, 0x8c, 0x01, 0x07],'serialization ext'), ([0x82, 0x8c, 0x01, 0x02, 0x01, 0x02], 'serialization ext packed')]:
    case('suffix '+nm, cls, d1=utf8_d1(bs+suffix))
# string table corruptions: replace first byte (size of string table)
case('string table size 0', cls, d1=utf8_d1([0]+bs[1:]))
case('string table size huge', cls, d1=utf8_d1([0xff,0xff,0xff,0xff,0x07]+bs[1:]))
case('string table varint eof', cls, d1=utf8_d1([0x80]))
case('string table malformed varint', cls, d1=utf8_d1([0xff]*11))
case('string table negative size', cls, d1=utf8_d1([0xff,0xff,0xff,0xff,0x0f]+bs))
rnd = random.Random(1234)
for i in range(30):
    b = list(bs)
    op = rnd.choice(['flip','set','ins','del'])
    pos = rnd.randrange(len(b))
    if op=='flip': b[pos] ^= 1 << rnd.randrange(8)
    elif op=='set': b[pos] = rnd.randrange(256)
    elif op=='ins': b.insert(pos, rnd.randrange(256))
    else: del b[pos]
    case('random %d %s@%d' % (i, op, pos), rnd.choice([cls, cls, data_cls]) if False else cls, d1=utf8_d1(b))
fbs = d1bytes(fields(ff))
for i in range(10):
    b = list(fbs); pos = rnd.randrange(len(b)); b[pos] = rnd.randrange(256)
    case('random ff %d set@%d' % (i, pos), ff, d1=utf8_d1(b))
sbs = d1bytes(fields(syn))
for i in range(8):
    b = list(sbs); pos = rnd.randrange(len(b)); b[pos] ^= 1 << rnd.randrange(8)
    case('random syn %d flip@%d' % (i, pos), syn, d1=utf8_d1(b))

def varint(v):
    v &= (1<<64)-1
    out=[]
    while True:
        b = v & 0x7f; v >>= 7
        if v: out.append(b|0x80)
        else: out.append(b); return out
def tag(f, wt): return varint((f<<3)|wt)
def ld(f, body): return tag(f,2)+varint(len(body))+body
def vi(f, v): return tag(f,0)+varint(v)
ann_unsigned = ld(25, vi(1,1)+ld(2, vi(1,1)+ld(2, vi(1,1)+vi(10,1))))
ann_ok = ld(25, vi(1,1)+ld(2, vi(1,1)+ld(2, vi(1,8)+vi(5,2))))
ann_enum = ld(25, vi(1,1)+ld(2, vi(1,1)+ld(2, vi(1,10)+vi(6,1)+vi(7,9999))))
ann_nested = ld(25, vi(1,1)+ld(2, vi(1,1)+ld(2, vi(1,11))))
ann_array = ld(25, vi(1,1)+ld(2, vi(1,1)+ld(2, vi(1,12)+ld(9, vi(1,8)+vi(5,77777)))))
deep = []
for i in range(70): deep = ld(10, vi(6,1)+deep)
deep63 = []
for i in range(62): deep63 = ld(10, vi(6,1)+deep63)
structural = [
    (ld(102, vi(11,6)), 'class local var missing name'),
    (ld(102, vi(2,9999)), 'class local var bad name'),
    (ld(102, vi(2,1)), 'class local var no return type'),
    (vi(31,5), 'version requirement id 5'),
    (vi(31,0)+ld(32, ld(1, vi(5, 9999))), 'version requirement bad message'),
    (vi(31,0)+ld(32, ld(1, vi(1, 3))), 'version requirement ok'),
    (vi(18000,7), 'serialization ext'),
    (ld(18000,[1,2]), 'serialization ext packed'),
    (vi(101,9999), 'module name bad'),
    (vi(103,9999), 'anonymous origin bad'),
    (vi(104,3), 'jvm class flags'),
    (ld(13,[]), 'enum entry without name'),
    (ld(13,vi(1,9999)), 'enum entry bad name'),
    (ld(13,vi(1,1)+ld(2,[])), 'enum entry annotation missing id'),
    (vi(4,9999), 'companion bad'),
    (vi(4,1), 'companion 1'),
    (vi(4,1)+vi(4,2), 'companion twice'),
    (ld(7,[1,2]), 'nested packed'),
    (ld(7,[1,0xff]), 'nested packed truncated'),
    (vi(7,9999), 'nested bad'),
    (ld(11, vi(2,1)), 'type alias no underlying'),
    (ld(11, vi(2,1)+ld(4,vi(6,1))), 'type alias no expanded'),
    (ld(11, vi(2,1)+ld(4,vi(6,1))+ld(6,vi(6,1))), 'type alias ok'),
    (ld(11, vi(2,1)+vi(5,999)), 'type alias bad type id'),
    (vi(2,50), 'supertype id oob'),
    (vi(2,-1 & 0xffffffff), 'supertype id negative'),
    (vi(17,1), 'inline underlying property name'),
    (vi(17,9999), 'inline underlying property name bad'),
    (vi(19,77), 'inline underlying type id oob'),
    (ld(18, vi(6,1))+ld(18, vi(9,3)), 'inline underlying type merged'),
    (vi(16,1), 'sealed subclass'),
    (vi(16,9999), 'sealed subclass bad'),
    (ld(8, ld(2, vi(2,0))), 'constructor param no type'),
    (ld(8, ld(2, vi(2,0)+ld(3, vi(9,1)))), 'constructor param type parameter name only'),
    (ld(8, ld(2, vi(2,0)+ld(3, vi(6,1))) + ld(100, vi(1,9999))), 'constructor signature bad name'),
    (ld(6, vi(9,5)), 'supertype unknown type parameter name'),
    (ld(6, vi(9,9999)), 'supertype unknown type parameter bad name'),
    (ld(6, []), 'supertype no classifier'),
    (ld(6, vi(7,3)), 'supertype type parameter id'),
    (ld(6, vi(12,1)), 'supertype type alias'),
    (ld(6, vi(6,1)+ld(2,[])), 'type argument missing type'),
    (ld(6, vi(6,1)+ld(2,vi(1,3))), 'type argument star'),
    (ld(6, vi(6,1)+ld(2,vi(1,7))), 'type argument unknown projection'),
    (ld(6, vi(6,1)+ld(2,vi(3,4444))), 'type argument type id oob'),
    (ld(6, vi(6,1)+ld(5,vi(6,1))+vi(4,9999)), 'flexible capabilities bad'),
    (ld(6, vi(6,1)+vi(4,9999)), 'capabilities without flexible'),
    (ld(6, vi(6,1)+ld(13,[])), 'abbreviated no classifier'),
    (ld(6, vi(6,1)+ld(100,[])), 'type annotation missing id'),
    (ld(6, vi(6,1)+ld(100,vi(1,9999))), 'type annotation bad id'),
    (ld(5, vi(1,0)+vi(2,1)+ld(5,[])), 'type parameter bad bound'),
    (ld(5, vi(1,0)), 'type parameter missing name'),
    (ld(5, vi(1,0)+vi(2,1)+ld(6,[3])), 'type parameter bound id'),
    (ld(5, vi(1,0)+vi(2,1)+vi(4,1))+ld(6, vi(9,1)), 'type parameter name resolves'),
    (ann_unsigned, 'annotation unsigned char'),
    (ann_ok, 'annotation string'),
    (ann_enum, 'annotation enum bad value'),
    (ann_nested, 'annotation nested default'),
    (ann_array, 'annotation array bad string'),
    (ld(25, []), 'annotation missing id'),
    (ld(6, deep), 'nesting 70'),
    (ld(6, deep63), 'nesting 63'),
    (ld(9, vi(2,1)+ld(3,vi(6,1))+ld(100, vi(2, 7777))), 'function signature bad desc'),
    (ld(9, vi(2,1)+ld(3,vi(6,1))+ld(100, vi(1, 7777))), 'function signature bad name'),
    (ld(9, vi(2,1)+ld(3,vi(6,1))+ld(6, vi(2,1)+ld(3,vi(9,4)))), 'function default signature type param'),
    (ld(9, vi(2,1)+ld(3,vi(6,1))+vi(101, 7777)), 'function lambda origin bad'),
    (ld(9, vi(2,1)+ld(3,vi(6,1))+ld(32, ld(1, vi(1,0)+ld(2, vi(5, 999))))), 'function contract type id'),
    (ld(9, vi(2,1)+ld(3,vi(6,1))+ld(32, ld(1, ld(2, vi(5, 999))))), 'function contract no effect type'),
    (ld(9, vi(2,1)), 'function no return type'),
    (ld(9, vi(2,1)+vi(7,9999)), 'function return type id oob'),
    (ld(9, vi(2,1)+ld(3,vi(6,1))+ld(10, [])), 'function context receiver no classifier'),
    (ld(9, vi(2,1)+ld(3,vi(6,1))+ld(10, [])+ld(13, vi(2,1)+ld(3,vi(6,1)))), 'function context param wins'),
    (ld(10, vi(2,1)+ld(3,vi(6,1))+ld(100, ld(1, vi(2, 8888)))), 'property field sig bad desc'),
    (ld(10, vi(2,1)+ld(3,vi(6,1))+ld(100, ld(3, vi(1, 8888)))), 'property getter sig bad'),
    (ld(10, vi(2,1)+ld(3,vi(6,1))+ld(100, ld(1, []))), 'property field sig default'),
    (ld(10, vi(2,1)+ld(3,vi(6,1))+ld(100, ld(1, [])) + ld(100, ld(1, vi(1, 2)))), 'property signature merged'),
    (ld(10, vi(2,1)+ld(3,vi(6,1))+vi(11, 1024+512)+ld(16,[])), 'property setter annotation missing id'),
    (ld(10, vi(2,1)+ld(3,vi(6,1))+vi(11, 512)+ld(16,vi(1,9999))), 'property no setter ignores setter annotation'),
    (ld(10, vi(2,1)+ld(3,vi(6,1))+ld(6, vi(2,1))), 'property setter param no type'),
    (ld(33, vi(1,1)), 'compiler plugin data missing data'),
    (ld(33, vi(1,1)+ld(2,[1,2,3])), 'compiler plugin data ok'),
    (vi(1, 1 << 10), 'flags data'),
    (vi(1, 6)+vi(1, 1030), 'flags last wins'),
    (vi(3, 9999), 'fq name bad'),
    (tag(3,5)+[1,2,3,4], 'fq name wrong wire type'),
    (tag(30,2)+varint(2)+vi(2,0), 'type table first nullable'),
]
for suffix, nm in structural:
    case('struct '+nm, cls, d1=utf8_d1(bs+suffix))
    if nm in ('version requirement id 5', 'class local var missing name'):
        case('struct '+nm+' mv 1.3', cls, d1=utf8_d1(bs+suffix), mv='[1, 3, 0]')
open('cases_in.txt','w').write(''.join(cases))
print(len(cases))
