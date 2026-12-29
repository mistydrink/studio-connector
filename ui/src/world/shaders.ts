export const AREAS = 6;
export const RINGS = 4;
export const TRACKS = 8;

const common = `#version 300 es
precision highp float;
uniform vec4 H[${RINGS}];
float back(float x){float c=1.9;float d=x-1.;return 1.+(c+1.)*d*d*d+c*d*d;}
float lift(vec2 at){float z=0.;for(int i=0;i<${RINGS};i++){float d=(distance(at,H[i].xy)-H[i].z)/11.;z+=H[i].w*exp(-d*d);}return z;}
`;

export const TOWN_VS = `${common}
layout(location=0)in vec3 p;layout(location=1)in vec3 n;layout(location=2)in vec3 c;layout(location=3)in vec4 g;layout(location=4)in vec3 v;
uniform mat4 M;uniform float W[${TRACKS}];uniform float I,K;uniform vec3 Q;uniform vec4 B;
out vec3 P,N,C,G;out float Z,Y;
void main(){
  float w=W[int(g.z)],k=g.x<=0.?1.:(w-g.x)/.85;
  vec3 q=p-v,nn=n;float hide=0.;
  int m=int(g.y+.5);
  Y=g.w;
  if(m==9){Y=(w-g.x)*150.-g.w;k=1.;if(w<g.x)hide=1.;}
  if(k<=0.)hide=1.;
  if(m==6){float a=K*1.7+g.w+lift(v.xy)*1.2,s=sin(a),o=cos(a);q.xy=mat2(o,s,-s,o)*q.xy;nn.xy=mat2(o,s,-s,o)*nn.xy;}
  if(m==5){float s=q.z*q.z*.0011;q.xy+=vec2(sin(K*1.1+v.x*.045+g.w*.3),cos(K*.9+v.y*.05))*s;vec2 d=v.xy-Q.xy;float f=exp(-dot(d,d)/1500.)*Q.z;q.xy+=normalize(d+.01)*f*s*9.;}
  if(m==7){float a=sin(K*.9+g.w)*.05;q.xz=mat2(cos(a),sin(a),-sin(a),cos(a))*q.xz;q.z+=sin(K*1.2+g.w)*.5;}
  float z=0.;
  if(k<1.){
    float f=min(k/.42,1.);
    z+=(1.-f*f)*34.;
    float s=mix(.55,1.,smoothstep(0.,.42,k));
    float u=k>.42?exp(-(k-.42)*7.)*cos((k-.42)*26.)*.3:-.12*f;
    q.xy*=s*(1.+u*.55);q.z*=s*(1.-u);
  }
  if(m==6){vec2 d=v.xy-Q.xy;z+=sin(K*2.1+g.w*1.3)*.35+exp(-dot(d,d)/220.)*Q.z*4.;}
  float far=distance(v.xy,vec2(210.,129.));
  float t=clamp((I-far/290.-(v.z>-1.?.28:0.))/.8,0.,1.);
  if(t<=0.)hide=1.;
  if(t<1.){float e=back(t);q*=mix(.35,1.,e);z-=(1.-e)*46.;}
  z+=lift(v.xy);
  if(m==1&&I>2.6&&H[0].w+H[1].w+H[2].w+H[3].w<=0.)hide=1.;
  if(m==4&&g.w>.5&&g.w<1.5)q.x+=B.x*sin(B.y*52.)*2.6;
  P=q+v+vec3(0.,0.,z);G=p;N=nn;C=c;Z=g.y;
  gl_Position=hide>.5?vec4(3.,3.,3.,1.):M*vec4(P,1.);
}`;

export const PERSON_VS = `${common}
layout(location=0)in vec3 p;layout(location=1)in vec3 n;layout(location=2)in vec3 c;layout(location=3)in vec4 g;
uniform mat4 M;uniform vec4 at,limb;uniform vec3 shirt,hair;uniform vec2 body;
out vec3 P,N,C,G;out float Z,Y;
vec3 bend(vec3 q,float a,float h){float s=sin(a),o=cos(a);q.z-=h;q.yz=mat2(o,s,-s,o)*q.yz;q.z+=h;return q;}
void main(){
  vec3 q=p,m=n;int b=int(g.w+.5);
  if(b==1){q=bend(q,limb.x,3.4);m=bend(m,limb.x,0.);}
  if(b==2){q=bend(q,limb.y,3.4);m=bend(m,limb.y,0.);}
  if(b==3){q=bend(q,limb.z,6.7);m=bend(m,limb.z,0.);}
  if(b==4){q=bend(q,limb.w,6.7);m=bend(m,limb.w,0.);}
  q*=1.42;q.xy*=1.+body.x*.6;q.z*=1.-body.x;q.y+=q.z*body.y;
  float s=sin(at.w),o=cos(at.w);mat2 r=mat2(o,s,-s,o);q.xy=r*q.xy;m.xy=r*m.xy;
  P=q+at.xyz+vec3(0.,0.,lift(at.xy));G=vec3(0.,0.,50.);N=m;C=c.r<-1.5?hair:c.r<-.5?shirt:c;Z=8.;Y=0.;
  gl_Position=M*vec4(P,1.);
}`;

export const DEPTH_FS = `#version 300 es
precision highp float;in float Z,Y;void main(){if(Z>8.5&&Y<0.)discard;}`;

export const LIT_FS = `#version 300 es
precision highp float;precision highp sampler2DShadow;
in vec3 P,N,C,G;in float Z,Y;out vec4 O;
uniform mat4 S,U;uniform sampler2DShadow s0,s1;uniform vec3 L,E;
uniform vec4 R[${AREAS}],A[${AREAS}],H[${RINGS}];uniform vec3 HC[${RINGS}];uniform float HA[${RINGS}];
uniform vec3 bg;uniform vec2 fog;uniform float K,I,surge,frozen;
float h(vec2 v){return fract(sin(dot(v,vec2(12.98,78.23)))*43758.5);}
float box(vec2 q,vec4 r){vec2 d=max(r.xy-q,q-r.zw);return length(max(d,0.))+min(max(d.x,d.y),0.);}
void main(){
  if(Z>8.5&&Y<0.)discard;
  vec3 n=normalize(N);if(dot(n,E-P)<0.)n=-n;
  float nl=max(dot(n,L),0.);
  vec3 q=(S*vec4(P+n*.7,1.)).xyz*.5+.5;float sh=0.;
  for(int i=-1;i<=1;i++)for(int j=-1;j<=1;j++)sh+=texture(s0,vec3(q.xy+vec2(i,j)*.00042,q.z-.0008));
  sh/=9.;
  vec3 w=(U*vec4(P+n*1.2,1.)).xyz*.5+.5;float ao=0.,ro=h(gl_FragCoord.xy)*6.28;
  for(int i=0;i<12;i++){float f=(float(i)+.5)/12.,r=sqrt(f)*.027,t=float(i)*2.4+ro;ao+=texture(s1,vec3(w.xy+vec2(cos(t),sin(t))*r,w.z-.004));}
  ao=mix(ao/12.,1.,.12);
  vec3 c=C;
  if(n.z>.9&&Z<.5&&G.z<.2&&G.y<224.)c*=.9+.12*h(floor(G.xy/2.4))+.12*h(floor(G.xy/17.));
  bool wet=Z>1.5&&Z<2.5&&n.z>.5;
  if(wet){float a=sin(P.x*.21+K*.8+2.*sin(P.y*.16+K*.5)),b=sin(P.y*.5-K*1.1+sin(P.x*.09));c*=1.+.22*a*b;c+=vec3(.35)*smoothstep(.82,1.,a*b);}
  float on=0.,rim=0.,cold=0.;
  for(int i=0;i<${AREAS};i++){
    float in1=1.-smoothstep(-2.,9.,box(P.xy,R[i]));
    float d=distance(P.xy,A[i].xy)+(h(floor(G.xy/3.))-.5)*9.;
    float e=in1*(1.-smoothstep(A[i].z-5.,A[i].z,d));
    rim=max(rim,in1*exp(-(d-A[i].z+4.)*(d-A[i].z+4.)/25.)*step(1.,A[i].z)*max(A[i].w,0.));
    if(e>on){on=e;cold=1.-step(.0,A[i].w);}
  }
  cold=max(cold,frozen);
  if(Z>7.5&&Z<8.5)on=1.;
  bool white=(Z>3.5&&Z<4.5)||Z>8.5;
  if(white)on=1.;
  float y=dot(c,vec3(.3,.55,.15));
  vec3 gr=mix(vec3(y),vec3(.17,.18,.20),.35)*vec3(.50,.53,.60);
  vec3 ice=mix(vec3(y),c,.18)*vec3(.62,.76,1.);
  vec3 al=mix(gr,mix(c,ice,cold*.85),on);
  vec3 sun=mix(vec3(.62,.66,.76),mix(vec3(1.38,1.27,1.08),vec3(.8,.9,1.1),cold),on);
  vec3 sky=mix(vec3(.20,.22,.27),vec3(.42,.50,.62),on);
  vec3 o=al*(sun*nl*sh+sky*(.45+.55*n.z)*ao+.10*ao);
  if(Z>2.5&&Z<3.5)o=mix(o,vec3(1.,.86,.58)*1.35,.18+.82*on*(1.-cold*.7));
  if(white)o=mix(o,vec3(.93),.6);
  if(Z>8.5){float s=mod(Y,1e4);float run=fract((s+K*62.)/120.);float glow=pow(run,7.);o=vec3(.62)+vec3(.9)*glow*(1.-frozen)+vec3(1.4)*exp(-Y*.05)*step(Y,90.);o+=surge*vec3(1.6)*pow(fract((s+K*190.)/90.),3.);}
  o+=rim*vec3(1.,.93,.75)*.95*(.35+al);
  for(int i=0;i<${RINGS};i++){float d=distance(P.xy,H[i].xy)-H[i].z;float r=exp(-d*d/14.)+.28*exp(-max(-d,0.)/16.)*step(d,0.);o+=HC[i]*r*HA[i]*(n.z>.4?1.:.45);}
  float far=distance(P.xy,vec2(210.,129.))-(I-.35)*290.;
  o+=vec3(.75,.82,1.)*.5*exp(-far*far/260.)*step(I,2.6);
  float dist=distance(P,E);
  o=mix(o,bg,smoothstep(fog.x,fog.y,dist)*.9);
  o=o/(1.+o*.18);
  O=vec4(pow(clamp(o*1.12,0.,1.),vec3(1./2.2)),1.);
}`;

export const SPARK_VS = `#version 300 es
precision highp float;
layout(location=0)in vec4 p;layout(location=1)in vec4 c;layout(location=2)in float a;
uniform mat4 M;uniform float px;out vec4 C;out float A;
void main(){gl_Position=M*vec4(p.xyz,1.);gl_PointSize=clamp(p.w*px/gl_Position.w,0.,220.);C=c;A=a;}`;

export const SPARK_FS = `#version 300 es
precision highp float;in vec4 C;in float A;out vec4 O;
void main(){vec2 d=gl_PointCoord*2.-1.;float r=dot(d,d);if(r>1.)discard;float s=A>.5?pow(1.-r,2.2):smoothstep(1.,.55,r);O=vec4(C.rgb*s*C.a,A>.5?0.:s*C.a);}`;
