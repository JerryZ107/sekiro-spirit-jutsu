"""Usage: python tools/summarize_direction.py battle_instinct.log. Absolute stats: N, median, p90, max."""
import sys,re,math,statistics as st
from collections import Counter
s=open(sys.argv[1],encoding='utf-8-sig',errors='ignore').read().split("DIRECTION trace ready")[-1]
def wrap(x):return (x+180)%360-180
def angle(x,z):return math.degrees(math.atan2(x,z))
def summary(xs):
 a=sorted(abs(x) for x in xs)
 if a:return [len(a),*[round(t,3) for t in (st.median(a),a[int(.9*len(a))],max(a))]]
rows={}
for f,p,v,k,stick,c,y,x,z in re.findall(r'DIRECTION input frame=(\d+) .*?press=(\S+) virtual=(\w+) .*?WDSA=\[(.*?)\] stick=(.*?) cam=(\S+) yaw=(\S+) xyz=\((.*?),[^,]+,(.*?)\)',s):
 w,d,b,a=[int(i=='true') for i in k.split(', ')]
 key=angle(d-a,w-b) if (w!=b or d!=a) and stick=='None' else None
 rows[int(f)]=(key,float(c),float(y),float(x),float(z),int(p,16),v)
refs={}
old=Counter()
for f,a,mode,o,x,z in re.findall(r'DIRECTION reference frame=(\d+) action=(\w+) mode=(\d+) old=\[(.*?)\] target=\[(.*?), [^,]+, (.*?),',s):
 refs[int(f),a]=float(x),float(z)
 old[o]+=1
refresh=[]
paired={}
for f,a,x,z,yaw in re.findall(r'DIRECTION reference frame=(\d+) action=(\w+) .*?published=\[([^,]+), [^,]+, ([^,]+), [^\]]+\] live_yaw=Some\(([^)]+)\)',s):
 frame=int(f)
 if frame not in rows or (frame,a) not in refs:continue
 _,_,_,px,pz,*_=rows[frame]
 tx,tz=refs[frame,a]
 refresh.append((wrap(angle(float(x)-px,float(z)-pz)-float(yaw)),wrap(angle(tx-px,tz-pz)-float(yaw))))
 paired[frame,a]=refresh[-1]
if refresh or 'live_yaw=' in s:
 print('yaw error vs live using input-frame position, published / refreshed:',*[summary(xs) for xs in zip(*refresh)],'fallback:',s.count('live_yaw=None'))
events=re.findall(r'DIRECTION hks frame=(\d+) action=(\w+) virtual=(\w+) KickAngle=(\S+) KickStickLevel=(\S+) JumpAngle=(\S+) JumpStickLevel=(\S+) MoveAngle=(\S+)',s)
all_diff=[]
print('inputs',len(rows),'refs',len(refs),'old',old.most_common(4),'events',Counter((a,v) for f,a,v,*_ in events))
for typ in ['step','jump']:
 controls=[];stable=[];turns=[];press_errors=[];large=[];continuous=[]
 errors=[];delays=[];out=[];rerr=[];diff=[];dist=[];traj=[]
 for f,a,v,k,kl,j,jl,m in events:
  f=int(f)
  if a!=typ or v!='true' or f not in rows:continue
  key,c,y,x,z,p,virt=rows[f]
  val=float(k if a=='step' else j)
  if key is None or float(kl if a=='step' else jl)<=0:continue
  err=wrap(val-key)
  errors.append(err)
  if abs(err)>10:out.append((f,key,val,p))
  if (f,a) in refs:
   X,Z=refs[f,a]
   rerr.append(wrap(angle(X-x,Z-z)-c));dist.append(math.hypot(X-x,Z-z));diff.append(wrap(err+rerr[-1]))
  if p & (0x2020 if typ=='step' else 0x10):
   delays.append(f)
   press_errors.append(err)
   if (f,a) in paired:controls.append(paired[f,a])
  end=min(rows,key=lambda u:abs(u-f-12))
  if abs(end-f-12)<=2:
   _,_,_,xx,zz,*_=rows[end]
   if math.hypot(xx-x,zz-z)>.5:
    traj.append(wrap(angle(xx-x,zz-z)-c-key))
    samples=[rows[t] for t in range(f,end+1) if t in rows]
    turn=max(abs(wrap(row[1]-c)) for row in samples)
    turns.append(turn)
    held=all(row[0]==key and row[-1]=='true' for row in samples)
    if all(row[-1]=='true' and row[0] in (None,key) for row in samples) and f in delays:
     continuous.append(traj[-1])
    if held and turn<=5 and f in delays:stable.append(traj[-1])
    if abs(traj[-1])>20:large.append((f,round(traj[-1],1),round(turn,1),held))
 print(typ,'continuous virtual and no changed direction',summary(continuous))
 print(typ,'paired pre/post',*[summary(col) for col in zip(*controls)],'press errors',summary(press_errors),'camera excursion',summary(turns),'stable trajectory',summary(stable),'large (frame,delta,turn,held)',large)
 all_diff.extend(diff)
 print(typ,'key_err',summary(errors),'within5',sum(abs(x)<=5 for x in errors),'press same frame',len(delays),'out',out[:10],'ref yaw err',summary(rerr),'net',summary(diff),'dist',summary(dist),'traj12',summary(traj))

print('matched to target bearing within 0.02 deg:',sum(abs(d)<.02 for d in all_diff),'of',len(all_diff))
