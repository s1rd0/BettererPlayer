#pragma once
#include "common.h"

// Port of Shock crates/shell/src/ui/reveal/lens.rs and reveal.rs.
// Coordinates are DIP until conversion to the native MorphParams constant buffer.
namespace glass {
constexpr float pour=.29f;
struct alignas(16) Morph {
    Box reach,root,popup,drop;
    float rootRadius,popupRadius,dropRadius,bridge;
    float glow[4];
    float fill,reveal,heat,settle;
    float scale,pad[3];
    Box kept;
};
static_assert(sizeof(Morph)==9*16 && offsetof(Morph,kept)==128);
inline float expand(float v) {
    v=sat(v);
    return 1-std::exp(-6.6f*v)*(std::cos(7.4f*v)+.6f*std::sin(7.4f*v))*(1-v*v*v);
}
inline float edge(float a,float b,float t) {
    return mix(a,b,min(1.f,t))+clamp((b-a)*max(t-1.f,0.f),-12.f,12.f);
}
inline Morph lens(Box from,Box to,float radius,float t,float dpi,Box viewport,Color tint,float power=1,bool home=false) {
    Morph m{};
    auto across=from.r()<=to.x, above=from.b()<=to.y, along=above&&across;
    float seed=clamp(min(from.w,from.h),50.f,90.f);
    float squeeze=smooth(t/.26f), rounded=from.h<=seed?smooth(t/.136f):squeeze;
    float sw=mix(from.w,seed*1.2f,squeeze), sh=mix(from.h,seed,rounded);
    float offset=along?max(0.f,from.w-sw)*.5f:0;
    float dx=to.cx()-from.cx(),dy=to.cy()-from.cy();
    float lead=smooth((t-.125f)/.41f),tail=smooth((t-.209f)/.37f);
    auto pull=[&](float v){return clamp(v,-612.f,612.f)*max(lead-tail,0.f);};
    float turn=across?smooth((t-pour)/.146f):1.f;
    float sx=pull(dx),sy=pull(dy)*turn;
    float cx=from.cx()+offset*(1-tail)+dx*tail+sx*.5f, cy=from.cy()+dy*turn*tail+sy*.5f;
    sw+=std::abs(sx);sh+=std::abs(sy);
    Box sweep{cx-sw*.5f,cy-sh*.5f,sw,sh};
    float travel=sat((t-pour)/(1-pour)),spread=expand(travel*travel*1.12f/(travel+.12f));
    float l=edge(sweep.x,to.x,spread), y=edge(sweep.y,to.y,spread);
    Box drop{l,y,edge(sweep.r(),to.r(),spread)-l,edge(sweep.b(),to.b(),spread)-y};
    float release=smooth(t/(along?.255f:.365f));
    float neck=along?smooth((t-.145f)/.11f):smooth((t-.196f)/.153f);
    Box root=from.center(from.w*(1-release),from.h*(1-release)).move(across?from.w*.25f*release:0,(!across&&above)?from.h*.25f*release:0);
    float round=min(90.f,min(drop.w,drop.h)*.5f),base=min(round,9.f);
    float settleRadius=smooth((t-.64f)/.28f);
    float bulge=smooth(t/.135f)*(1-smooth((t-.41f)/.42f));
    m.root=root.scale(dpi);m.drop=drop.scale(dpi);m.popup=to.scale(dpi);
    m.rootRadius=base*dpi;m.popupRadius=radius*dpi;
    m.dropRadius=mix(mix(base,round,bulge),min(radius,round),settleRadius)*dpi;
    m.bridge=24*dpi*smooth(t/.085f)*(1-neck);
    m.fill=smooth((t-pour)/.315f);
    m.reveal=home?1.f:sat((t-.31f)/.286f);
    m.heat=.915f*smooth(t/.065f)*(1-smooth((t-.44f)/.41f))*power;
    m.settle=smooth((t-.82f)/.18f);
    m.glow[0]=float((tint>>16)&255)/255;m.glow[1]=float((tint>>8)&255)/255;
    m.glow[2]=float(tint&255)/255;m.glow[3]=1;
    m.scale=dpi;m.kept=viewport;
    auto bounds=m.root.join(m.drop).join(m.popup).pad(-64*dpi).intersect(viewport);
    m.reach={std::floor(bounds.x),std::floor(bounds.y),std::ceil(bounds.r())-std::floor(bounds.x),std::ceil(bounds.b())-std::floor(bounds.y)};
    return m;
}

// Reversible timing keeps the lens continuous on fast repeated clicks.
struct Motion {
    double start=0, duration=0;
    float begin=0,end=0;
    bool running(double now)const {return duration>0 && now<start+duration;}
    float at(double now)const{return running(now)?mix(begin,end,sat(float((now-start)/duration))):end;}
    void direct(float value) {begin=end=value;duration=0;}
    void toward(float value,double now,double ms) {
        begin=at(now);end=value;start=now;duration=std::abs(end-begin)*ms;
    }
    void open(double now,double ms) {direct(0);toward(1,now,ms);}
};
}
