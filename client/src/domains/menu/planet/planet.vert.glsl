#version 300 es
precision highp float;
in vec3 aPosition;
in vec3 normal;
in vec3 tint;
in float kind;
uniform vec3 angles;
uniform float pointScale;
out vec3 pos,N,col;
flat out float mode;
vec3 transform(vec3 p){
    float x=angles.x,y=angles.y,z=angles.z;
    vec3 a=vec3(p.x*cos(x)+p.z*sin(x),p.y,p.z*cos(x)-p.x*sin(x));
    vec3 b=vec3(a.x,a.y*cos(y)-a.z*sin(y),a.y*sin(y)+a.z*cos(y));
    return vec3(b.x*cos(z)-b.y*sin(z),b.x*sin(z)+b.y*cos(z),b.z);
}
void main(){
    pos=transform(aPosition);
    N=transform(normal);
    col=tint;
    mode=kind;
    gl_Position=vec4(pos.xy*vec2(.9,-.9),-pos.z*.75,1.);
    gl_PointSize=kind*pointScale;
}
