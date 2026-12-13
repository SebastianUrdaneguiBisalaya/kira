/** The GLSL of the granite slab: speckled stone with the Kira mark cut into it, lit by one light. */
export const vertexShader = "attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}";

/**
 * Uniforms: `R` canvas size, `F` screen focus, `U` mark focus, `L` light, `S` scale, `Z` zoom,
 * `C` how far the mark is cut through, `E` bevel width and `G` brightness.
 */
export const fragmentShader = `precision highp float;uniform vec2 R,F,U,L;uniform float S,Z,C,E,G;uniform vec2 V[11];
float h(vec2 p){p=fract(p*vec2(123.34,345.45));p+=dot(p,p+34.345);return fract(p.x*p.y);}
float sd(vec2 p){float d=dot(p-V[0],p-V[0]),s=1.;vec2 a=V[10];for(int i=0;i<11;i++){vec2 b=V[i],e=a-b,w=p-b,q=w-e*clamp(dot(w,e)/dot(e,e),0.,1.);d=min(d,dot(q,q));
bool x=p.y>=b.y,y=p.y<a.y,z=e.x*w.y>e.y*w.x;if((x&&y&&z)||(!x&&!y&&!z))s=-s;a=b;}return s*sqrt(d);}
vec3 cell(vec2 p){vec2 i=floor(p),f=fract(p),id=i;float m=9.,n=9.;for(int y=-1;y<2;y++)for(int x=-1;x<2;x++){vec2 g=vec2(x,y),c=i+g;vec2 o=g+vec2(h(c),h(c+7.7))-f;float d=dot(o,o);if(d<m){n=m;m=d;id=c;}else if(d<n)n=d;}return vec3(h(id+3.1),h(id+9.4),sqrt(n)-sqrt(m));}
void main(){vec2 f=vec2(gl_FragCoord.x,R.y-gl_FragCoord.y);float k=S*Z;vec2 p=(f-F)/k+U;
float d=sd(p)*k;vec2 g=vec2(sd(p+vec2(1.5,0.))-sd(p-vec2(1.5,0.)),sd(p+vec2(0.,1.5))-sd(p-vec2(0.,1.5)));g/=max(length(g),1e-4);
float B=E*(.6+.4*Z);float bev=smoothstep(0.,-1.,d)*smoothstep(-B-1.,-B,d),in_=smoothstep(.5,-.5,d);
vec2 q=p*S/E*7.6;vec3 a=cell(q*.42),b=cell(q*1.15+40.);
float t=a.x*.55+b.x*.45;vec3 col=mix(vec3(.034),vec3(.2,.198,.2),smoothstep(.45,.95,t));
col=mix(col,vec3(.36,.225,.19),step(.91,a.y)*.7);col=mix(col,vec3(.36),step(.95,b.y)*.8);col*=.72+.28*smoothstep(0.,.25,a.z);
vec2 l=L-f;float dist=length(l)/R.y;vec3 ld=normalize(vec3(l/R.y,.34));
vec3 n=normalize(vec3((vec2(a.x,a.y)-.5)*.2+(vec2(b.x,b.y)-.5)*.2,1.));n=normalize(n+vec3(-g*bev*1.35,0.));
float fall=1./(1.+dist*dist*5.);float df=max(dot(n,ld),0.)*fall;vec3 hv=normalize(ld+vec3(0.,0.,1.));float sp=pow(max(dot(n,hv),0.),60.)*fall;
float sh=1.;if(d<0.){float o=sd(p+l/max(length(l),1e-3)*B*2.2/k)*k;sh=mix(.28,1.,smoothstep(2.,-B*1.4,o));}
float fl=in_*(1.-bev);col=mix(col,mix(vec3(.05,.046,.046),col,.3),fl);
vec3 c=col*(.2+3.1*df*sh)+vec3(1.,.95,.9)*sp*(.1+.75*step(.8,b.y))*sh;c+=vec3(1.,.8,.72)*bev*df*.62;c+=vec3(.5,.3,.25)*fl*fall*sh*.16;
float al=1.-C*smoothstep(-B*.8,-B-1.,d);gl_FragColor=vec4(c*al*G,al);}`;
