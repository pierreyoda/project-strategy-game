"""Balanced portrait sampler and additional modular meshes."""
import math
from random import Random
from math import sin,cos,pi

def cast(seed, fresh=False):
    # Stratify the sample so short runs still cover the whole library.
    styles='Coils Waves Bob Crop Bun Quiff Fringe Bald Curls Page Silver Sweep Waves Plait Crop Bob Quiff Bun Fade Fringe Coils Silver Page Curls'.split()
    tones='bb6238 e99e68 ffb277 89462c ffc292 c27a50 e99965 9e5032 713926 f5af7e d6824a f8bf99'.split()
    shades='261931 ead6cd 281c36 241827 9c4124 35222a 121529 d4c2b6 231728 dd9047 84818a 642c1d'.split()
    tints='ffac08 00a19e d53421 3276ee 7545d9 198951 e05077 1994bd'.split()
    controls={5,6,14}
    previous=cast(47) if fresh else []
    if fresh:
        # Keep jaw profiles and compatible hairstyles together.
        shuffle=Random(seed)
        for group in (0,1):
            slots=[j for j,f in enumerate(previous) if (f['model']==1)==group and j+1 not in controls]
            pool=[styles[j] for j in slots]
            for _ in range(100):
                shuffle.shuffle(pool)
                if all(styles[j]!=style for j,style in zip(slots,pool)):break
            for j,style in zip(slots,pool):styles[j]=style
        shuffle.shuffle(tones)
        shuffle.shuffle(shades)
        shuffle.shuffle(tints)
    result=[]
    for j,style in enumerate(styles):
        if fresh and j+1 in controls:
            result.append(previous[j])
            continue
        rng=Random(seed*101+j)
        pick=rng.choice
        man=style in ('Waves','Crop','Quiff','Bald','Silver','Fade') or j in (8,23)
        if fresh:man=previous[j]['model']==1
        model=1 if man else 0 if style in ('Coils','Bun','Plait') else 2
        skin=tones[j] if j<12 else tones[(j*5+5)%12]
        color=shades[j] if j<12 else shades[(j*7+4)%12]
        shadow=''.join('%02x'%int(int(skin[k:k+2],16)*.47) for k in (0,2,4))
        face=dict(id=j+1,model=model,style=style,skin=skin,hair=color,shadow=shadow,
                  nation=tints[(j+j//8*3)%8],iris=pick(['613415','442324','326168','46432b']),
                  lip=pick(['ad241a','982821','a9392b']),width=rng.randint(-6,6),jaw=rng.randint(-10,9),
                  length=rng.randint(-5,9),spacing=rng.randint(33,38),reach=rng.randint(18,23),
                  tilt=rng.randint(0,3) if man else rng.randint(2,5),level=rng.randint(-2,4),
                  lid=rng.randint(5,9) if man else rng.randint(8,12),arch=rng.randint(-4,4),
                  weight=rng.uniform(.72,1.22),tip=rng.randint(-32,-24),nose=rng.uniform(.81,1.32),
                  projection=rng.uniform(.71,1.16),smile=rng.randint(-6,5),mouth=rng.uniform(.86,1.13),
                  yaw=rng.randint(1,29),mirror=bool(rng.randrange(2)),mature=style in ('Silver','Bald','Waves'),
                  specs=j in (2,7,10,13,16,19,23),beard='none')
        face['raise']=max(0,face['level']+face['lid']-10)
        face['gaze']=face['yaw']*.14
        if man:
            face['beard']={1:'full',5:'short',7:'goatee',8:'none',10:'mustache',12:'short',14:'full',16:'none',18:'mustache',23:'short'}.get(j,'none')
        if fresh:
            face['specs']=j in (0,3,8,11,15,21)
            if man:
                face['beard']={1:'short',3:'mustache',7:'none',8:'goatee',10:'none',12:'full',14:'short',16:'none',18:'full',21:'mustache',23:'none'}[j]
            result.append(face)
            continue
        if j<3:
            face.update(width=0,jaw=0,length=0,yaw=[32,17,-7][j],mirror=False,spacing=36,
                        reach=21,tip=-28,nose=1.28 if man else .87,projection=1 if man else .77,
                        arch=0,level=4 if man else 0,lid=6 if man else 10,weight=1,
                        tilt=0 if man else 4,gaze=[4,3,-1][j],smile=2,iris='613415')
        if j==2:face.update(jaw=-4,spacing=37,tilt=3,tip=-26,reach=20)
        if j==20:face.update(hair='673221',yaw=18,spacing=35,tilt=3)
        if j==10:face['yaw']=27
        if j==17:face['hair']='b2a19a'
        if j==23:face.update(hair='5c382c',jaw=-2,skin='ce804d')
        result.append(face)
    return result

def hairdo(context,style):
    part,ball,tube,hair,man=[context[k] for k in ('part','ball','tube','hair','man')]
    part('Hair • '+style)
    w=97 if man else 84
    def lock(points):
        tube('Lock',points,hair,6)
    if style not in ('Bald','Silver'):
        ball('Cap',(0,15,68),(w+9,99,72),hair,3)
    for s in (-1,1):
        if style in ('Silver','Bald'):
            lock([(s*(w-22),13,97,5,12),(s*(w-6),6,63,18,44),(s*w,-6,32,12,39),(s*(w-3),-21,-1,3,7)])
        else:
            lock([(s*37,-51,93,26,29),(s*(w-7),-35,65,21,38),(s*w,-18,32,15,33),(s*(w-3),-22,-12,2,6)])
    if style=='Bald':return
    if style in ('Crop','Fade','Silver','Quiff','Sweep'):
        if style=='Silver':
            ball('Crown',(0,21,79),(99,89,61),hair,3)
            lock([(32,-77,77,5,7),(58,-62,91,21,24),(85,-29,67,20,36),(96,-18,14,5,17)])
        if style=='Fade':
            for j in range(9):
                x=(j-4)*18
                ball('Coil',(x,-62+x*x/160,82+5*cos(j)),(21,27,19),hair)
            return
        if style=='Crop':
            ball('Crop',(0,-23,91),(96,66,46),hair,3)
            for k in range(-4,5):
                x=k*17
                z=82-abs(k)*3
                lock([(x-16,-85+2*k*k,z-24+5*sin(k),1,1),(x,-84+2*k*k,z+1,15,18),(x+16,-57+2*k*k,z+38+8*cos(k),19,21),(x+27,-18,z+58,1,1)])
            return
        for k in range(3):
            z=(12 if style=='Quiff' else -5)+k*13
            y=-87+k*20
            lock([(49,y,68+k*8,3,7),(15,y,100+z,23,26),(-43+k*6,y+4,109+z,24,29),(-82,y+20,91+z,20,24),(-119+k*8,y+29,98+z+9*k,1,2)])
        if style=='Sweep':
            lock([(58,-64,74,6,8),(2,-94,99,20,21),(-68,-81,61,23,21),(-97,-62,1,1,1)])
    if style=='Curls':
        for k in range(3):
            for j in range(12):
                a=(j+k*.4)*pi/6
                r=[91,83,49][k]
                ball('Curl',(r*sin(a),-r*cos(a)*.95,[49+23*cos(a),96,128][k]+6*sin(j*4)),(27,29,26),hair)
        for j in range(5):
            x=(j-2)*31
            lock([(x-20,-95+x*x/160,54+5*sin(j),1,1),(x-10,-93+x*x/160,82,20,21),(x+16,-64,107,18,17),(x+20,-35,129,1,1)])
        ball('Top',(0,0,124),(51,56,36),hair)
    if style in ('Plait','Bun'):
        ball('Chignon',(0,62,118),(62,63,50),hair,3)
        for k in range(-3,4):
            x=k*20
            lock([(x-11,-85+2*k*k,65-2*k*k+6*sin(k),1,2),(x,-81+2*k*k,94-2*k*k,16,14),(x*.79+19,-29,133-2*k*k,17,17),(x*.6,53,128,6,9)])
        lock([(-57,33,125,1,1),(-39,12,144,15,17),(23,11,161,16,16),(62,25,130,1,1)])
        if style=='Plait':
            for j in range(9):
                ball('Braid',(-91+7*sin(j*3),28-j*6,39-21*j),(24-j,27-j,23),hair)
        else:
            for s in (-1,1):ball('Stud',(s*(w+6),-15,-40),(6,6,7),context['gold'])
    if style in ('Page','Fringe'):
        length=-126 if style=='Fringe' else -58
        ball('Back',(0,45,0),(110,70,129 if style=='Fringe' else 94),hair,3)
        for s in (-1,1):
            lock([(s*9,-34,113,24,41),(s*62,-42,102,36,43),(s*91,-33,54,30,58),(s*99,-27,-25,27,54),(s*105,-18,length+11,24,48),(s*132,-25,length-9,1,2)])
            lock([(s*64,-62,99,1,1),(s*92,-79,45,13,14),(s*91,-79,length+24,15,16),(s*75,-70,length-12,1,1)])
        if style=='Fringe':
            for j in range(-3,4):
                x=j*21
                lock([(x*.56,-32,131,18,26),(x,-77+j*j*2,99,19,19),(x,-90+j*j*2,55,18,12),(x-9,-95+j*j*2,38+7*cos(j*2),1,2)])
        else:
            lock([(26,-58,86,3,5),(12,-79,101,32,30),(-55,-77,73,30,28),(-95,-58,7,5,8)])

# Width at jaw angle, angle height, chin width, chin length, masseter width,
# and cheekbone width relative to the original skull. Slots keep the gallery balanced.
JAW_PROFILES = {
    'square':     (89, -74, 62,  1, 94, 98),
    'diamond':    (68, -65, 30,  2, 82, 99),
    'long':       (76, -73, 42, 10, 83, 91),
    'tapered':    (67, -67, 25, -2, 82, 96),
    'broad':      (94, -70, 56, -5, 96, 99),
    'oval':       (78, -61, 49, -4, 90, 97),
    'angular':    (84, -77, 41,  7, 86, 94),
}
def jaw_profile(face):
    shapes=('square','diamond','broad','oval','long','tapered','angular',
            'broad','diamond','square','oval','tapered')
    male_ids=(2,4,6,8,9,11,13,15,17,19,22,24)
    name=shapes[male_ids.index(face['id'])]
    a,z,c,l,m,b=JAW_PROFILES[name]
    return (a+face['jaw']*.34,z,c+face['width']*.45,l,m,b)

def shape_head(rows,face):
    a,z,c,l,m,b=jaw_profile(face)
    w=face['width']
    chin=-96-l-face['length']
    if face['beard'] in ('short','full'):
        # Leave clearance behind the sideburns and the underside of the beard.
        a-=13
        m-=6
        z+=7
        c-=9
        chin+=5
    return [(chin,c*.49,20,-42),(chin+4,c,43,-30),
            (chin+10,c+(a-c)*.41,58,-20),(z,a+w*.65,69,-12),
            (-46,m+w*.8,79,-4),(-26,b+w-3,85,-1),(-13,b+w,86,1)]+rows[7:]

def shape_hair(obj,label,soft=False):
    # Keep subdivision on the original mesh. Crease longitudinal edges more
    # strongly than the cross sections so broad flat planes follow each lock.
    mesh=obj.data
    crease=mesh.attributes.new('crease_edge','FLOAT','EDGE')
    if len(mesh.polygons[0].vertices)==3:
        # Break up the circular silhouette of large hair masses and curls.
        curl=label in ('Curl','Twist','Braid','Coil')
        exponent=(.84 if curl else .91) if soft else (.71 if curl else .80)
        for v in mesh.vertices:
            x,y,z=v.co
            v.co=tuple(math.copysign(abs(q)**exponent,q) for q in (x,y,z))
            if curl:
                v.co.x+=.21*z
                v.co.z+=.1*x
        for e in mesh.edges:crease.data[e.index].value=(.41 if curl else .14) if soft else (.62 if curl else .26)
    else:
        n=max(len(p.vertices) for p in mesh.polygons)
        for e in mesh.edges:
            a,b=e.vertices
            longitudinal, transverse=(.64,.24) if soft else (.91,.53)
            crease.data[e.index].value=longitudinal if abs(a-b)==n else transverse
