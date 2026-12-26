# Added volume of the round between two tapered bosses (numerical check, no kernel).
# R(z) = R0 - t*z, axes 2c apart, ball radius r, height H.
import numpy as np, math
def setup(R0,t,c,r):
    ca=1/math.sqrt(1+t*t); return ca,t*ca
def volume(R0,t,c,r,H,n=700):
    ca,sa=setup(R0,t,c,r); rho=lambda z:R0-t*z+r/ca; zap=(R0+r/ca-c)/t
    zc=np.linspace(r*sa-3*r,zap,6000); yc=np.sqrt(np.maximum(rho(zc)**2-c*c,0))
    # contact line x(z): contact height zk=zc-r sa, x=-c + (R(zk)) * c/rho
    zk=zc-r*sa; xk=-c+(R0-t*zk)*c/rho(zc)
    zs=(np.arange(n)+.5)*(zk[-1]/n); V=0
    for z in zs:
        xl=np.interp(z,zk,xk)   # contact x (negative)
        xs=xl+(np.arange(n)+.5)*(-2*xl/n)
        rad=r*r-xs[:,None]**2-(z-zc[None,:])**2
        ye=np.where(rad>=0,yc[None,:]-np.sqrt(np.maximum(rad,0)),np.inf).min(1)
        Rz=R0-t*z; ax=np.minimum(np.abs(xs+c),np.abs(xs-c)); yk=np.sqrt(np.maximum(Rz*Rz-ax*ax,0))
        th=np.where(np.isfinite(ye),np.maximum(ye-yk,0),0); V+=2*th.sum()*(-2*xl/n)*(zk[-1]/n)
    return V
for n in (350, 700, 1000):
    print(n, volume(25, .5, 30, 14, 30, n=n))
