#version 300 es
precision highp float;
in vec3 pos,N,col;
flat in float mode;
const vec3 light = normalize(vec3(-.87,.55,.31));
out vec4 frag;
void main(){
    vec3 n=normalize(pos);
    float d=dot(light,n),face=dot(light,N),edge=pow(1.-clamp(n.z,0.,1.),3.);
    float sun=smoothstep(-.30,.65,d);
    if(mode>2.5){
        float k=(1.-smoothstep(.0,.48,length(gl_PointCoord-.5)))*(1.-sun);
        frag=vec4(col*k,k);
        return;
    }
    if(mode>1.5){
        float k=.50*smoothstep(.04,.44,n.z)*(.25+.75*sun);
        frag=vec4(col*k,k);
        return;
    }
    vec3 day=col*(.86+.22*face+.09*d);
    vec3 night=vec3(.014,.057,.14)+col*vec3(.13,.21,.33);
    vec3 color=mix(night,day,sun);
    color+=vec3(.19,.055,.005)*exp(-19.*d*d);
    float hot=max(dot(n,normalize(light+vec3(0,0,1))),0.);
    if(mode>.5)color+=vec3(1.,.72,.35)*pow(hot,28.)*.55;
    vec3 air=mix(vec3(.23,.57,.73),vec3(1.,.69,.32),smoothstep(-.3,.28,d));
    color=mix(color,air,edge*.65);
    frag=vec4(color,1.);
}
