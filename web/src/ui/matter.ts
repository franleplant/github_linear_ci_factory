// Draws the body of an object: soft balls that melt together, of one material that goes from a
// hollow bubble to a full pearl. `body.tsx` says what it means and where the balls are.

/** The most parts one body can have. */
export const MOST = 12;

const vertex = "attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}";
const fragment = `precision highp float;
uniform vec2 size;uniform float time,dark;
uniform vec4 ball[${MOST}];  // place and radius
uniform vec4 made[${MOST}];  // solid, broken, alive, pointed at

// How far p is from the surface, and what the surface nearest to it is made of.
float far(vec3 p,out vec4 m){
  float s=0.;vec4 a=vec4(0.);
  for(int i=0;i<${MOST};i++){
    if(ball[i].w<.01)continue;
    vec3 q=p-ball[i].xyz;float d=length(q)-ball[i].w;
    d+=made[i].y*.07*abs(sin(q.x*19.+q.y*7.)*sin(q.y*17.-q.z*9.)*sin(q.z*15.+q.x*5.));
    d+=made[i].z*.022*sin(q.y*13.+time*3.+q.x*6.)*sin(q.x*11.-time*2.3);
    float e=exp(-10.*d);s+=e;a+=made[i]*e;
  }
  m=a/max(s,1e-20);return -log(max(s,1e-20))/10.;
}
void main(){
  float unit=size.y*.5,edge=1.6/unit;
  vec3 p=vec3((gl_FragCoord.xy-size*.5)/unit,1.3),c=p;
  vec4 m=vec4(0.),n4;float d,near=9.;bool hit=false;
  for(int i=0;i<44;i++){
    d=far(p,n4);
    if(d<near){near=d;c=p;m=n4;}
    if(d<.0025){hit=true;break;}
    p.z-=d*.88;if(p.z<-1.4)break;
  }
  if(near>edge){gl_FragColor=vec4(0.);return;}
  vec2 e=vec2(.006,-.006);
  vec3 n=normalize(e.xyy*far(c+e.xyy,n4)+e.yyx*far(c+e.yyx,n4)+e.yxy*far(c+e.yxy,n4)+e.xxx*far(c+e.xxx,n4));
  float v=clamp(n.z,0.,1.),rim=pow(1.-v,2.6),solid=smoothstep(0.,.85,m.x);
  // The film: its color depends on how much of it the light goes through.
  float thick=.55+.75*v+.34*n.y+.22*sin(c.x*2.6+c.y*1.7+time*.18)+.12*n.x;
  vec3 film=.5+.5*cos(6.2831*(thick*1.25+vec3(0.,.31,.62)));
  vec3 r=reflect(vec3(0.,0.,-1.),n);
  float window=smoothstep(.45,.95,r.y+.25*r.x),strip=smoothstep(.12,0.,abs(r.x+.62))*smoothstep(-.7,.2,r.y),low=smoothstep(.5,1.,-r.y);
  float lit=.5+.5*dot(n,normalize(vec3(-.35,.8,.55)));
  vec3 full=mix(vec3(.97,.955,.965),film,.34)*mix(.52+.52*lit,.3+.74*lit,dark);
  vec3 thin=mix(film,vec3(1.),.25)*mix(.62+.3*lit,.3+.5*lit,dark);
  vec3 col=mix(thin,full,solid)+film*rim*mix(.75,.22,solid)+window*.42+strip*.5+film.gbr*low*.16+film*m.w*.16;
  float crack=smoothstep(.1,0.,abs(sin(c.x*19.+c.y*11.)*sin(c.y*15.-c.z*9.)));
  vec3 broken=mix(vec3(.9,.2,.1),vec3(.35,.03,.03),crack*.8)*(.45+.7*lit)+vec3(1.,.7,.6)*window*.22;
  col=mix(col,broken,smoothstep(.25,.7,m.y));
  float there=max(solid*solid,smoothstep(.2,.6,m.y));
  float a=mix(clamp(rim*1.25+(window+strip)*.6+.07,0.,1.),1.,there)*(hit?1.:1.-clamp(near/edge,0.,1.));
  gl_FragColor=vec4(clamp(col,0.,1.)*a,a);
}`;

export type Matter = {
  /** No graphics chip draws it, so it takes the time that the page needs. */
  slow: boolean;
  draw(balls: Float32Array, made: Float32Array, time: number, dark: boolean): void;
};

/** Nothing where the browser cannot draw it. */
export function matter(canvas: HTMLCanvasElement): Matter | null {
  const wanted: WebGLContextAttributes = { premultipliedAlpha: true, antialias: false, powerPreference: "low-power" };
  const gl = canvas.getContext("webgl", wanted);
  if (!gl) return null;
  const drawer = String(gl.getParameter(gl.getExtension("WEBGL_debug_renderer_info")?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER));
  const program = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
    const shader = gl.createShader(type);
    if (!shader) return null;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const a = gl.getAttribLocation(program, "a");
  gl.enableVertexAttribArray(a);
  gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
  const at = (name: string) => gl.getUniformLocation(program, name);
  const [size, time, dark, ball, made] = [at("size"), at("time"), at("dark"), at("ball"), at("made")];
  return {
    slow: /swiftshader|llvmpipe|software|basic render/i.test(drawer),
    draw(balls, of, now, night) {
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.uniform2f(size, canvas.width, canvas.height);
      gl.uniform1f(time, now);
      gl.uniform1f(dark, night ? 1 : 0);
      gl.uniform4fv(ball, balls);
      gl.uniform4fv(made, of);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
}

/** Where each part is: the core in the middle and the others around it, touching. */
export function places(parts: number, broken: (i: number) => boolean): { x: number; y: number; z: number; r: number }[] {
  const around = parts - 1;
  const r = around <= 4 ? 0.29 : around <= 7 ? 0.23 : 0.17;
  return Array.from({ length: parts }, (_, i) => {
    if (i === 0) return { x: 0, y: 0, z: 0, r: around ? 0.4 : 0.6 };
    const turn = ((i - 1) / Math.max(3, around)) * 2 * Math.PI + 0.9 + 0.16 * Math.sin(i * 2.4);
    const off = 0.4 + r * (broken(i) ? 0.85 : 0.55 + 0.12 * Math.sin(i * 1.7));
    return { x: Math.cos(turn) * off, y: Math.sin(turn) * off, z: i % 2 ? 0.12 : -0.08, r };
  });
}
