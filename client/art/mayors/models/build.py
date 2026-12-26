"""Generate Asterra's interchangeable Blender portrait parts. Local Z up, front -Y."""
import bpy, math, sys, os
from math import sin,cos,pi,sqrt,radians
from mathutils import Vector
from pathlib import Path
out=Path(__file__).parent.resolve()
bpy.ops.wm.read_factory_settings(use_empty=True)
sc=bpy.context.scene
sc.render.engine='CYCLES'
sc.cycles.samples=int(os.getenv('SAMPLES','8'))
sc.cycles.max_bounces=3
sc.cycles.use_denoising=True
sc.render.film_transparent=True
sc.render.resolution_percentage=100
sc.render.resolution_x=sc.render.resolution_y=int(os.getenv('SIZE','440'))
sc.view_settings.view_transform='Khronos PBR Neutral'
sc.world=bpy.data.worlds.new('Studio')
sc.world.color=(.56,.51,.59)
def rgb(code):
    return tuple(((int(code[j:j+2],16)/255+.055)/1.055)**2.4 for j in (0,2,4))
def mat(name,code,glow=0):
    m=bpy.data.materials.new(name)
    m.diffuse_color=(*rgb(code),1)
    m.use_nodes=True
    p=m.node_tree.nodes.get('Principled BSDF')
    p.inputs['Base Color'].default_value=m.diffuse_color
    p.inputs['Roughness'].default_value=.78
    p.inputs['Specular IOR Level'].default_value=.12
    if glow:
        p.inputs['Emission Color'].default_value=m.diffuse_color
        p.inputs['Emission Strength'].default_value=glow
    return m
ink=mat('Ink','171324')
navy=mat('Midnight','222642')
ivory=mat('Porcelain','ffe6c3')
gold=mat('Gold','ffb319')
badge=mat('Beacon','04eafb',1.5)
white=mat('Sclera','fff0dd')
shine=mat('Glint','ffffff',1)
pupil=mat('Pupil','100c15')
iris=mat('Amber','673518')
bronze=mat('Copper','963d18')
def obj(name,data,parent=None):
    o=bpy.data.objects.new(name,data)
    sc.collection.objects.link(o)
    o.parent=parent
    return o
def part(name,parent=None):
    global layer
    layer=obj(name,None,parent or root)
    return layer
def mesh(name,verts,faces,m,bevel=0):
    import bmesh
    data=bpy.data.meshes.new(name)
    data.from_pydata(verts,[],faces)
    bm=bmesh.new()
    bm.from_mesh(data)
    bmesh.ops.recalc_face_normals(bm,faces=list(bm.faces))
    bm.to_mesh(data)
    bm.free()
    o=obj(name,data,layer)
    data.materials.append(m)
    if bevel:
        mod=o.modifiers.new('Chamfer','BEVEL')
        mod.width=bevel
        mod.segments=1
    return o
def loft(name,rows,m,closed=True,cap=True,bevel=0):
    n=len(rows[0]); end=n*(len(rows)-1)
    faces=[(j+i,j+(i+1)%n,j+n+(i+1)%n,j+n+i) for j in range(0,end,n) for i in range(n if closed else n-1)]
    if cap:faces.extend([tuple(reversed(range(n))),tuple(range(end,end+n))])
    return mesh(name,[p for row in rows for p in row],faces,m,bevel)
def ring(z,w,d,cy=0,n=16):
    return [(w*sin(2*pi*j/n),cy-d*cos(2*pi*j/n),z) for j in range(n)]
def ball(name,loc,scale,m,sub=2):
    import bmesh
    b=bmesh.new()
    bmesh.ops.create_icosphere(b,subdivisions=sub,radius=1)
    data=bpy.data.meshes.new(name)
    b.to_mesh(data);b.free()
    o=obj(name,data,layer)
    o.scale=scale;o.location=loc
    data.materials.append(m)
    return o
def tube(name,points,m,n=8,axis=(0,1,0),bevel=0):
    rows=[]
    for i,(*_,a,b) in enumerate(points):
        P=Vector(points[i][:3])
        t=(Vector(points[min(i+1,len(points)-1)][:3])-Vector(points[max(i-1,0)][:3])).normalized()
        u=t.cross(Vector(axis)).normalized()
        v=u.cross(t)
        rows.append([P+a*cos(2*pi*j/n)*u+b*sin(2*pi*j/n)*v for j in range(n)])
    return loft(name,rows,m,bevel=bevel)
def wire(name,pts,r,m,n=8):
    return tube(name,[(*p,r,r) for p in pts],m,n)
def block(name,pts,m,depth=5,b=1):
    return loft(name,[pts,[(x,y+depth,z) for x,y,z in pts]],m,bevel=b)
def uniform():
    part('Uniform')
    loft('Dress coat',[ring(-268,192,84),ring(-188,185,78),ring(-152,163,75),ring(-127,94,62),ring(-118,62,54)],ivory)
    loft('Undershirt',[ring(-253,64,114),ring(-188,58,102),ring(-136,63,79),ring(-116,61,72),ring(-114,59,68)],navy)
    for s in (-1,1):
        a=[(s*19,-104,-218),(s*30,-72,-120),(s*84,-17,-92),(s*95,-37,-163)]
        block('High collar',a,ivory,14,2)
        block('Nation stripe',[(s*34,-97,-171),(s*40,-78,-124),(s*85,-23,-100),(s*89,-27,-119),(s*52,-75,-139),(s*49,-92,-177)],nation,3,.6)
    block('Clasp',[(-24,-101,-162),(24,-101,-162),(24,-101,-141),(-24,-101,-141)],ink,12)
    block('ID',[(-18,-103,-158),(18,-103,-158),(18,-103,-146),(-18,-103,-146)],badge,3)
def head():
    part('Head')
    loft('Neck',[ring(-145,45,43),ring(-40,43,42)],skin)
    loft('Cranium',[ring(*r,n=48) for r in rows],skin)
    for s in (-1,1):
        ball('Ear',(s*width,0,-23),(19,14,29),skin)
        ball('Concha',(s*(width+5),-11,-22),(8,4,13),shadow)
        ball('Tragus',(s*width,-13,-28),(5,3,7),skin)
        tube('Helix',[(s*x,-14,z,r,r) for x,z,r in [(width-7,-23,3),(width,-7,5),(width+11,-9,5),(width+15,-19,4),(width+6,-39,2)]],skin)
    # Bridge and alar planes share the face's surface at the sides.
    # Taper the bridge into the brow. Two extra loops keep the tip defined.
    tip = face.get('tip', -28 if man else -30)
    breadth = face.get('nose', 1.24 if man else .87)
    depth = face.get('projection', 1 if man else .77)
    ridge=[]
    for z,w,d in [(23,10,-1),(10,9,2),(-7,9,7),(tip+6,12,16),
                  (tip+1,17,23),(tip-2,18,23),(tip-7,15,12),(tip-9,6,-1)]:
        w *= breadth
        ridge.append([(x*w,F(x*w,z)-d*k*depth,z) for x,k in
                      [(-1,-.28),(-.86,.24),(-.48,.88),(-.27,1),(.27,1),(.48,.88),(.86,.24),(1,-.28)]])
    loft('Nose',ridge,skin,False,False)
    for s in (-1,1):
        x=s*8*breadth
        ball('Nostril',(x,F(x,tip-6)-12*depth,tip-6),(3*breadth,2,1.35),shadow)
def F(x,z):
    for (z0,a,b,c),(z1,d,e,f) in zip(rows,rows[1:]):
        if z0<=z<=z1:
            t=(z-z0)/(z1-z0)
            return c+(f-c)*t-(b+(e-b)*t)*sqrt(max(.01,1-(x/(a+(d-a)*t))**2))
    raise ValueError(z)
def features():
    part('Expression')
    for s in (-1,1):
        spacing=face.get('spacing',36)
        reach=face.get('reach',21)
        tilt=face.get('tilt',.4 if man else 4)
        level=face.get('level',4 if man else 0)
        def eye(t,h):
            x=s*(spacing+reach*t)
            z=tilt*t+(1-t*t)*h+level
            return (x,F(x,z)-2-(1-t*t)*3,z)
        ts=[j/8 for j in range(-8,9)]
        top=face.get('lid',5.7 if man else 10)
        loft('Almond eye',[[eye(t,h) for t in ts] for h in [-5,0,top]],white,False,False)
        # Conform iris to the curved almond and clip at both lids.
        cx=s*spacing-face.get("gaze",[4,3,-1][i])
        cz=level+2.6
        def disc(name,r,material,depth):
            grid=[]
            for j in range(21):
                u=(j-10)*.09999
                x=cx+u*r
                t=(s*x-spacing)/reach
                dz=r*sqrt(1-u*u)
                lo=max(cz-dz,eye(t,-5)[2])
                hi=min(cz+dz,eye(t,top)[2])
                grid.append([(x,eye(t,0)[1]-depth,z) for z in [lo,(hi+lo)/2,hi]])
            loft(name,grid,material,False,False)
        disc('Limbal ring',9 if man else 10.6,ink,.33)
        disc('Iris',7 if man else 9,iris,.60)
        disc('Pupil',5.2 if man else 6.2,pupil,.86)
        ball('Catchlight',(cx-3,eye((s*(cx-3)-spacing)/reach,0)[1]-1.2,cz+2),(1.38,1,1.38),shine)
        lash=[]
        for t in ts:
            X,Y,Z=eye(t,top)
            lash.append((X,Y-1,Z, (.65+(1-t*t)*1.55 if man else .65+(t+1)*1.58),2))
        lash.append((s*(spacing+reach+(2 if man else 8)),F(s*(spacing+reach+(2 if man else 8)),7)-1,level+tilt+(0 if man else 8),.25,.25))
        tube('Lashes',lash,ink)
        fold=[]
        for t in ts:
            X,Y,Z=eye(t,top)
            Z+=6+(1-t*t)*3
            fold.append((X,F(X,Z)-.15,Z,(1.05-t*t)*1.12,1))
        if face.get('mature',man):
            tube('Lid fold',fold,shadow)
            tube('Lower lid',[(x,y+1,z-6,(1-t*t)*1.3,1) for t in ts for x,y,z in [eye(t,-5)]],skin)


        brow=[(11,19,4),(26,26,5),(44,31,5),(62,23,.4)] if not man else [(10,19,8),(32,26,10),(50,27,9),(64,19,3)]
        arch=face.get('arch',0)
        brow=[(x,z+arch*(x-30)/22+face.get('raise',0),r*face.get('weight',1)) for x,z,r in brow]
        tube('Brow',[(s*x,F(x,z)-4,z,r,5) for x,z,r in [brow[0],(brow[0][0]+1,brow[0][1],brow[0][2]),*brow[1:]]],hair if man else ink,6)
    mouth=[]
    for x,z,r in [(-32,-46,.3),(-22,-50,3),(-8,-52,5),(0,-53,4),(8,-52,5),(22,-50,3),(32,-46,.3)]:
        z+=abs(x)/32*face.get('smile',1)
        x*=face.get('mouth',1)
        mouth.append((x,F(x,z)-.9,z,r,2))
    if not man:
        tube('Lip',mouth,lips)
        tube('Lower lip',[(x,y,z-r*1.12,r*.98,3) for x,y,z,r,d in mouth],lips)
    if man:
        tube('Mouth',[(x,F(x,z)-4,z-1,r*.63,3) for x,y,z,r,d in mouth],shadow)
    if not man:wire('Smile',[(x,y-2,z-r*.6) for x,y,z,r,d in mouth],1.25,shadow)
def hairdo(style):
    part('Hair • '+style)
    ball('Crown',(0,21,91 if man else 70),(width+11,97,68),hair,3)
    if style=='Coils':
        ball('Cap',(0,16,56),(99,89,84),hair,3)

        for j in range(10):
            t=2*pi*j/10
            ball('Curl',(54*cos(t),78+16*sin(j*4),53+57*sin(t)),(53,59,53),hair,2)
        ball('Puff',(0,89,70),(90,72,90),hair)
        for j in range(13):
            t=(j-6)*.28
            ball('Twist',((width+4)*sin(t),-68*cos(t),85-72*(1-cos(t))),(28,28,24),hair)
        tube('Braided ridge',[(-97,25,4,15,20),(-96,-12,56,21,21),(-73,-51,87,20,20),(-32,-76,106,26,26),(10,-79,108,16,14),(66,-49,84,5,4)],hair,7)
        if series:
            tube('Ridge',[(-105,8,43,1,3),(-96,-37,83,10,14),(-54,-64,122,16,19),(-14,-62,142,13,12),(35,-57,128,1,3)],hair,6)
        part('Hoops')
        for s in (-1,1):
            wire('Hoop',[(s*(width+6+10*cos(j*pi/10)),-13,-55+14*sin(j*pi/10)) for j in range(-1,22)],3.8,gold)
    if style=='Bob':
        tube('Taper', [(-88,-56,30,12,17),(-100,-56,-35,16,19),(-77,-54,-99,.5,1)],hair)

        curtain=[]
        for z,r,d,cut in [(121,69,72, .62),(86,100,98,.56),(1,125,114,.73),(-59,117,107,.86),(-93,95,89,1.14)]:
            curtain.append([(r*sin(t),-d*cos(t)+6,z+8*cos(5*t)) for t in [cut+(2*pi-2*cut)*j/20 for j in range(21)]])
        o=loft('Bob',curtain,hair,False,False)
        o.modifiers.new('Thickness','SOLIDIFY').thickness=14
        tube('Sweep',[(49,-47,84,8,12),(21,-61,119,23,25),(-19,-56,126,40,44),(-65,-54,91,42,45),(-105,-52,34,32,34),(-122,-53,-34,19,18),(-105,-41,-105,1,1)],hair,7)
        tube('Part',[(34,-74,89,5,8),(60,-65,86,20,21),(91,-52,41,23,24),(112,-44,-6,16,22),(108,-26,-68,1,1)],hair,7)
        tube('Fringe',[(30,-88,99,3,6),(-16,-84,88,16,13),(-72,-79,42,22,17),(-128,-75,-38,1,2)],hair,6)
        if series:
            tube('Blade',[(25,-80,105,1,1),(-36,-91,93,13,14),(-88,-91,33,12,10),(-126,-76,-25,1,1)],hair,6)
    if style=='Waves':
        tube('Quiff',[(28,-98,67,1,1),(24,-94,124,19,19),(-14,-72,160,20,24),(-58,-44,151,1,1)],hair,8)

        for s in (-1,1):
            tube('Side wave',[(s*45,-63,99,19,23),(s*82,-41,75,31,42),(s*98,-21,45,21,41),(s*94,3,-13,5,18)],hair)
            tube('Side lock',[(s*37,-83,100,5,8),(s*74,-66,78,22,22),(s*101,-30,73,21,25),(s*113,19,92,2,3)],hair)
            tube('Nape',[(s*74,26,38,22,32),(s*80,48,-34,27,34),(s*100,62,-41,18,22),(s*122,69,-25,1,1)],hair)
        tube('Pompadour',[(31,-87,68,3,4),(13,-79,131,31,34),(-29,-66,135,31,38),(-68,-54,115,23,35),(-104,-33,105,14,24),(-119,-9,127,1,1)],hair,7)
        tube('Forelock',[(29,-97,67,2,4),(-4,-100,110,16,16),(-41,-94,116,18,20),(-83,-74,80,11,15),(-113,-53,90,1,1)],hair,6)
def facial_hair(kind='full'):
    if kind in ('full','short','goatee'):
        part('Beard')
        strips=[]
        length={'full':16,'short':5,'goatee':13}[kind]
        for h in range(5):
            row=[]
            for j in range(-16,17):
                a=j*pi/(84 if kind=='goatee' else 32)
                k=abs(sin(a))
                top=-62-17*math.exp(-((k-.32)/.115)**2)+81*k**3
                if kind=='goatee':top=-62-23*k
                bottom=-96-length+56*k**2+(-face.get('length',0)*(1-k))
                z=top+(bottom-top)*[0,.12,.58,.91,1][h]
                x=(width+[0,4,7,5,-7][h])*sin(a)
                y=-[88,95,97,88,58][h]*cos(a)
                if series:
                    angle,corner,chin,extra,_,_=catalog['jaw_profile'](face)
                    if kind!='goatee':
                        # Carry chin width and jaw angle into the beard silhouette.
                        z-=extra*(1-k)*h/4
                        z+=(corner+65)*k*(1-k)*h*.72
                        x*=1+((chin-43)*.006+(angle-80)*.005)*(1-k**3)*h/4
                        # Wrap the masseter as the jaw widens toward the ear.
                        breadth=max(0,angle-78)
                        x+=math.copysign(breadth*.4*k*k,x)
                        z-=(breadth*.52+5)*k*k*h/4
                        y-=breadth*.65*k*k
                    else:
                        z-=extra*h/4
                if kind=='goatee':
                    x*=.72
                    y+=6+26*(abs(j)/16)**3
                    z+=6*(abs(j)/16)**3
                    if series and fresh:
                        # Taper the goatee and wrap both cheeks below the mustache.
                        x*=[1.58,1.52,1.18,.76,.58][h]
                        z+=[14,12,4,0,0][h]*abs(j/16)**1.4
                        y+=9*abs(j/16)**2
                row.append((x,y,z))
            strips.append(row)
        o=loft('Trimmed beard',strips,hair,False,False)
        o.modifiers.new('Thickness','SOLIDIFY').thickness=12
    if kind not in ('short','none'):
        part('Mustache')
        for s in (-1,1):
            tube('Mustache',[(s*x,y,z,r,d) for x,y,z,r,d in
                 [(-4,-95,-42,6,6),(4,-96,-42,7,7),(24,-94,-39,8,8),
                  (37,-88,-38,9,9),(43,-85,-40,8,8),(53,-79,-57,5,6),(58,-74,-64,.5,1)]],hair,8)
def specs():
    part('Spectacles')
    for s in (-1,1):
        wire('Rim',[(s*(38+29*cos(t)),-94+11*cos(t),-1+27*sin(t)) for t in [pi*j/16 for j in range(-1,34)]],2.7,bronze)
        wire('Temple',[(s*66,-83,4),(s*79,-77,4),(s*93,0,1)],3,bronze)
    wire('Bridge',[(-11,-105,1),(0,-106,5),(11,-105,1)],2.2,bronze)
def aim(o):
    o.rotation_euler=(-o.location).to_track_quat('-Z','Y').to_euler()
def light(name,position,power,color,size):
    data=bpy.data.lights.new(name,'AREA')
    o=obj(name,data);o.location=position;aim(o)
    data.energy=power*10000;data.shape='DISK';data.size=size;data.color=color
light('Key',(-350,-420,500),625,(1,.90,.85),290)
light('Fill',(290,-375,120),295,(1,.91,.86),400)
light('Edge',(-300,140,210),1300,(.89,.71,1),200)
cam=obj('Camera',bpy.data.cameras.new('Portrait'))
sc.camera=cam
cam.data.type='ORTHO';cam.data.ortho_scale=410;cam.data.clip_end=3000
cam.location=(0,-900,25);aim(cam)
actors=[]
series=os.getenv('CAST')
bake=os.getenv('MAYOR_BAKE')
if series:
    import runpy
    catalog=runpy.run_path(str(out/'cast.py'))
    fresh=bool(os.getenv('FRESH'))
    cast=catalog['cast'](int(series),fresh)
    out=Path(bake) if bake else out/('fresh' if fresh else 'cast')
    out.mkdir(exist_ok=True)
    import json
    if not bake:(out/'traits.json').write_text(json.dumps(cast,indent=2))
    selection=os.getenv('PICKS','')
    if selection:cast=[cast[int(k)-1] for k in selection.split(',')]
else:
    cast=[dict(style=style,model=i) for i,style in enumerate(['Coils','Waves','Bob'])]
for face in cast:
    i=face['model']
    style=face['style']
    root=obj(style,None); actors.append(root)
    man=i==1
    skin=mat(style+' complexion',['bb6238','e99e68','ffb277'][i])
    hair=mat(style+' hair',['261931','ead6cd','281c36'][i])
    shadow=mat(style+' umber',['601f12','843f25','9b4026'][i])
    lips=mat(style+' vermilion',['982a1a','aa4731','c13222'][i])
    nation=mat(style+' nation',['ffac08','00a19e','d53421'][i])
    width=97 if man else 84
    rows=[(-96,15,20,-42),(-88,45 if man else 34,50,-29),(-67,85 if man else 62,68,-13),(-46,width-12,79,-4),(-28,width-4,85,-1),(-13,width,86,1),(6,width-1,82,1),(32,width,86,1),(66,width-4,83,3),(93,width-16,70,6),(117,45,46,9),(127,12,16,9)]
    if series:
        skin=mat('Complexion',face['skin'])
        hair=mat('Hair',face['hair'])
        shadow=mat('Umber',face['shadow'])
        lips=mat('Lips',face['lip'])
        nation=mat('Nation',face['nation'])
        iris=mat('Iris',face['iris'])
        if bake:
            # Neutral albedo retains the sculpted shadows for runtime palettes.
            for material in (skin,hair,nation):
                material.node_tree.nodes.get('Principled BSDF').inputs['Base Color'].default_value=(*rgb('bcbcbc'),1)
        width+=face['width']
        rows=[(z+(min(0,z)/96)*face['length'],
               w+face['width']*min(1,w/72)+(face['jaw']-(6 if man else 0))*max(0,1-abs(z+70)/32),d,c)
              for z,w,d,c in rows]
    if series and man:rows=catalog["shape_head"](rows,face)
    uniform()
    layer.rotation_euler.z=radians([-12,0,0][i])
    head();features()
    if style in ('Coils','Bob','Waves'):hairdo(style)
    else:catalog['hairdo'](globals(),style)
    if man:facial_hair(face.get('beard','full'))
    if face.get('specs',i==2):specs()
    for o in root.children_recursive:
        if o.type!='MESH':continue
        label=o.name.split('.')[0]
        if series and o.parent.name.startswith('Hair'):
            catalog['shape_hair'](o,label,face['id'] in (5,6,14))
        if label in ['High collar','Nation stripe','Clasp','ID']:continue
        for poly in o.data.polygons:poly.use_smooth=True
        mod=o.modifiers.new('Portrait resolution','SUBSURF')
        mod.levels=mod.render_levels=2 if label in ['Curl','Crown','Puff','Twist','Pupil','Iris','Almond eye','Catchlight','Lashes','Hoop','Rim'] else 3
        if label in ['Brow','Lashes','Quiff','Forelock','Pompadour','Fringe','Sweep','Part','Side wave','Mustache','Lip','Lower lip']:
            # Keep the original angular profile while rounding the surface.
            mod.levels=mod.render_levels=2
        if label in ['Almond eye','Iris','Pupil','Limbal ring']:mod.subdivision_type='SIMPLE'
    root.rotation_euler.z=radians([34,17,-7][i])
    root.location.x=[1,-7,7][i]
    if series:
        root.rotation_euler.z=radians(face['yaw'])
        root.location.x=-face['yaw']*.32
        for g in root.children:
            if g.name.startswith('Uniform'):g.rotation_euler.z=-root.rotation_euler.z*.5
            if g.name.startswith('Hair'):g.scale.x=width/(97 if man else 84)
        if face['mirror']:root.scale.x=-1
def show(index):
    for j,a in enumerate(actors):
        for o in a.children_recursive:
            o.hide_render=j!=index
            o.hide_viewport=j!=index
def render(name):
    sc.render.filepath=str(out/(name+'.png'))
    bpy.ops.render.render(write_still=True)
sc.render.image_settings.file_format='PNG'
sc.render.image_settings.color_mode='RGBA'
for i,a in enumerate(actors):
    show(i)
    bpy.context.view_layer.update()
    deps=bpy.context.evaluated_depsgraph_get()
    print('Triangles',a.name,sum(len(o.evaluated_get(deps).data.loop_triangles) for o in a.children_recursive if o.type=='MESH'))
    if os.getenv('GLB'):
        bpy.ops.export_scene.gltf(filepath=str(out/(a.name+'.glb')),use_visible=True,export_apply=True,export_cameras=False,export_lights=False)
    if bake:
        index=str(cast[i]['id']-1+(0 if fresh else 24))
        render(index)
        # One unlit mask for the visible skin, hair (including facial hair)
        # and nation stripe. Other geometry occludes the masks normally.
        materials={}
        for o in a.children_recursive:
            if o.type!='MESH':continue
            material=o.active_material
            channel=material.name.split('.')[0]
            if channel not in materials:
                mask=mat('Mask','000000')
                nodes=mask.node_tree.nodes
                source=nodes.new('ShaderNodeEmission')
                source.inputs['Color'].default_value=(*(float(channel==c) for c in ('Complexion','Hair','Nation')),1)
                mask.node_tree.links.new(source.outputs[0],nodes.get('Material Output').inputs['Surface'])
                materials[channel]=mask
            o.active_material=materials[channel]
        sc.view_settings.view_transform='Raw'
        sc.cycles.use_denoising=False
        render(index+'-mask')
        sc.cycles.use_denoising=True
        sc.view_settings.view_transform='Khronos PBR Neutral'
    else:
        render(str(cast[i]['id']) if series else str(i))
    if not series and os.getenv('EXTRA'):
        original=a.rotation_euler.z
        a.rotation_euler.z=radians(-49)
        render('side'+str(i))
        a.rotation_euler.z=original
if not series and os.getenv('EXTRA'):
    for idx,actor in enumerate(actors):
        show(idx)
        other=actors[2-idx]
        borrowed=[]
        for group in actor.children:
            if group.name.startswith(('Hair','Hoops','Spectacles')) and idx!=1 or group.name.startswith('Beard'):
                for item in group.children:item.hide_render=True
        for group in other.children:
            if (idx!=1 and group.name.startswith(('Hair','Spectacles','Hoops'))) or group.name.startswith('Uniform'):
                if group.name.startswith('Uniform'):
                    for old in actor.children:
                        if old.name.startswith('Uniform'):
                            for item in old.children:item.hide_render=True
                    group=next(g for g in actors[(idx+1)%3].children if g.name.startswith('Uniform'))
                borrowed.append((group,group.parent))
                group.parent=actor
                for item in group.children:item.hide_render=False;item.hide_viewport=False
        render('swap'+str(idx))
        for group,owner in borrowed:group.parent=owner
if series:print("Cast complete")
show(0)
bpy.context.preferences.filepaths.save_version=0
if not series:bpy.ops.wm.save_as_mainfile(filepath=str(out/'mayors.blend'))
