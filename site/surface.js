// Orthographic projection of a sampled height field. Draw the far faces
// first so the nearer ridges hide the grid behind them.
export function plot(container) {
  const canvas = document.createElement("canvas");
  canvas.width = 1800;
  canvas.height = 1320;
  const ctx = canvas.getContext("2d");
  ctx.scale(3, 3);
  const project = (x, y, z) => [300 + 139*x - 119*y, 263 + 51*x + 67*y - z];
  const hump = (x, y) => Math.exp(-x*x - y*y);
  const height = (x, y) => 35 + 180*hump((x-.19)*2.25,(y+.12)*2.7)
    + 72*hump((x+.9)*2.8,(y-.24)*2.6)
    + 60*hump((x-.98)*2.6,(y-.86)*3.6)
    - 50*hump((x+.4)*2.7,(y-.44)*3.1);
  const point = (x,y) => project(x,y,height(x,y));
  function line(points, color, width = .8, fill) {
    ctx.beginPath();
    for (const [x,y] of points) ctx.lineTo(x,y);
    if (fill) {
      ctx.fillStyle = fill;
      ctx.fill();
    }
    ctx.lineWidth = width;
    ctx.strokeStyle = color;
    ctx.stroke();
  }
  function dot([x,y], r, color) {
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.arc(x,y,r,0,Math.PI*2);
    ctx.fill();
  }
  for (let x=16; x<600; x+=16) {
    for (let y=16; y<430; y+=16) {
      const opacity = .36 * Math.max(0, 1 - ((x-300)/310)**2 - ((y-220)/240)**2);
      dot([x,y],.86,`rgba(126,190,193,${opacity})`);
    }
  }
  const plane = (x,y) => project(x,y,-17);
  const length = 1.13;
  for (let i=-10; i<=10; i++) {
    line([plane(i/10,-1),plane(i/10,1)],"#27404a",.55);
    line([plane(-1,i/10),plane(1,i/10)],"#27404a",.55);
  }
  for (const end of [plane(length,-1),plane(-1,length),project(-1,-1,105)]) {
    line([plane(-1,-1),end],"#6e9195");
  }
  // Sample both axes with the same subdivision to keep intersections exact.
  const n = 46;
  const grid = Array.from({length:n+1},(_,i)=>Array.from({length:n+1},(_,j)=>point(i*2/n-1,j*2/n-1)));
  for(let i=0; i<n; i++) {
    for(let j=0; j<n; j++) {
      const corners=[grid[i][j],grid[i+1][j],grid[i+1][j+1],grid[i][j+1],grid[i][j]];
      const t = Math.min(1, Math.max(0,height(i*2/n-1,j*2/n-1)/215));
      const shade = 15+Math.round(37*t);
      const color = `hsl(${183-24*t} 55% ${37+38*t}%)`;
      line(corners,color,.67,`rgb(12,${shade+19},${shade+25})`);
    }
  }
  const gold = "#ffd497";
  const [x,y] = grid[28][20];
  line(grid[28].slice(20),gold,1.45);
  line(grid.slice(28).map(row=>row[20]),gold,1.45);
  ctx.setLineDash([3,4]);
  line([[x,y],[x,280],[x+42,296]],"rgba(255,212,151,.65)");
  for(const [i,j] of [[0,46],[46,0],[46,46],[28,46],[46,20]]) {
    const base = plane(i*2/n-1,j*2/n-1);
    line([grid[i][j],base],"#769295");
    dot(base,2,"#91b3b3");
  }
  ctx.setLineDash([]);
  line([[x+6,y-3],[x+46,y-27],[x+85,y-27]],gold);
  dot([x,y],12,"rgba(255,210,143,.16)");
  dot([x,y],5,gold);
  for(const p of [grid[28][46],grid[46][20]]) dot(p,3.3,gold);
  ctx.font="italic 21px Georgia, serif";
  ctx.fillStyle=gold;
  ctx.fillText("f (x, y)",x+94,y-22);
  ctx.fillStyle="#9cb7bb";
  ctx.fillText("x",577,277);
  ctx.fillText("y",10,306);
  ctx.fillText("z",273,35);
  container.append(canvas);
}
