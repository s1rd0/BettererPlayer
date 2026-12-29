#pragma once
#include <windows.h>
#include <windowsx.h>
#include <shellapi.h>
#include <shlobj.h>
#include <shlwapi.h>
#include <dwmapi.h>
#include <d3d11.h>
#include <dxgi1_3.h>
#include <d2d1_1.h>
#include <d2d1_1helper.h>
#include <dwrite_3.h>
#include <wincodec.h>
#include <wrl/client.h>
#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <cstdint>
#include <cstring>
#include <cwctype>
#include <deque>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iomanip>
#include <map>
#include <memory>
#include <mutex>
#include <numeric>
#include <optional>
#include <random>
#include <set>
#include <span>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <tuple>
#include <unordered_map>
#include <utility>
#include <vector>

#ifdef small
#undef small
#endif
using Microsoft::WRL::ComPtr;
using std::wstring, std::wstring_view, std::string, std::string_view, std::vector;
using std::clamp, std::min, std::max, std::to_wstring;
namespace fs = std::filesystem;
using Color = uint32_t;
using i64 = int64_t;
using Clock = std::chrono::steady_clock;
constexpr wchar_t Title[] = L"Betterer Player";
constexpr UINT WM_NEW_FRAME = WM_APP + 22;
constexpr UINT WM_BROWSER_READY = WM_APP + 23;
constexpr UINT WM_META_READY = WM_APP + 24;
constexpr UINT WM_MEDIA_READY = WM_APP + 25;
constexpr UINT WM_VLC_NOTICE = WM_APP + 26;
constexpr UINT WM_FRAME_TICK = WM_APP + 27;

inline double ticks() { return std::chrono::duration<double, std::milli>(Clock::now().time_since_epoch()).count(); }
inline void check(HRESULT hr, const char* op = "DirectX") {
    if (FAILED(hr)) {
        std::ostringstream s; s << op << " (0x" << std::hex << (unsigned)hr << ")";
        throw std::runtime_error(s.str());
    }
}
inline wstring wide(string_view s, UINT code=CP_UTF8) {
    if (s.empty()) return {};
    int n = MultiByteToWideChar(code,0,s.data(),(int)s.size(),nullptr,0);
    wstring out(n,L'\0');
    if (n) MultiByteToWideChar(code,0,s.data(),(int)s.size(),out.data(),n);
    return out;
}
inline string utf8(wstring_view s) {
    if (s.empty()) return {};
    int n = WideCharToMultiByte(CP_UTF8,0,s.data(),(int)s.size(),nullptr,0,nullptr,nullptr);
    string out(n,'\0');
    if (n) WideCharToMultiByte(CP_UTF8,0,s.data(),(int)s.size(),out.data(),n,nullptr,nullptr);
    return out;
}
inline wstring lower(wstring s) {
    if (!s.empty()) CharLowerBuffW(s.data(),(DWORD)s.size());
    return s;
}
inline wstring trim(wstring s) {
    const auto a=s.find_first_not_of(L" \t\r\n\ufeff");
    if (a==wstring::npos) return {};
    return s.substr(a,s.find_last_not_of(L" \t\r\n")-a+1);
}
inline wstring unquote(wstring s) {
    s=trim(s);
    if(s.size()>1 && s.front()==L'"' && s.back()==L'"') return s.substr(1,s.size()-2);
    return s;
}
inline wstring number(double v,int decimals=1) {
    wchar_t buf[96]{}; swprintf_s(buf, L"%.*f", decimals, v); return buf;
}
inline wstring signedNumber(int v) { return (v>0?L"+":L"")+to_wstring(v); }
inline wstring timestamp(i64 ms,bool hours=false) {
    if (ms<0) return L"--:--";
    int sec=(int)(ms/1000); wchar_t buf[48]{};
    if (hours || sec>=3600) swprintf_s(buf,L"%02d:%02d:%02d",sec/3600,(sec/60)%60,sec%60);
    else swprintf_s(buf,L"%02d:%02d",sec/60,sec%60);
    return buf;
}
inline wstring bytesLabel(uint64_t bytes) {
    if (bytes>=1073741824) return number(bytes/1073741824.)+L" GB";
    if (bytes>=1048576) return number(bytes/1048576.)+L" MB";
    if (bytes>=1024) return number(bytes/1024.,0)+L" KB";
    return to_wstring(bytes)+L" B";
}
inline fs::path known(REFKNOWNFOLDERID id) {
    PWSTR p=nullptr; fs::path r;
    if (SUCCEEDED(SHGetKnownFolderPath(id,KF_FLAG_DONT_VERIFY,nullptr,&p))) {r=p;CoTaskMemFree(p);}
    return r;
}
inline fs::path executableDir() {
    wchar_t p[32768]{}; GetModuleFileNameW(nullptr,p,(DWORD)std::size(p)); return fs::path(p).parent_path();
}
inline bool isURL(const wstring &s) {
    auto i=s.find(L"://"); return i!=wstring::npos && i>1 && i<12;
}
inline bool streamURL(const wstring &s) {
    auto i=s.find(L"://");
    if(i==wstring::npos || i>9 || i+3>=s.size() || s.find_first_of(L"\r\n\t")!=wstring::npos) return false;
    auto scheme=lower(s.substr(0,i));
    for(auto x : {L"http",L"https",L"rtsp",L"rtmp",L"rtp",L"udp",L"mms",L"srt",L"ftp"}) if (scheme==x) return true;
    return false;
}
inline bool discURL(const wstring &s) {
    return s.starts_with(L"dvd:///")||s.starts_with(L"bluray:///")||s.starts_with(L"cdda:///");
}
inline wstring displayName(const wstring &s) {
    if (discURL(s)) return L"Płyta "+s.substr(s.size()>3?s.size()-3:0);
    if (isURL(s)) {
        wstring url = s.substr(s.find(L"://")+3);
        url = url.substr(0,url.find_first_of(L"?#"));
        size_t at=url.find(L'@'); if(at<url.find(L'/')) url.erase(0,at+1);
        return url;
    }
    return fs::path(s).filename().wstring();
}
inline wstring fileKey(const wstring &s) { return isURL(s)?s:lower(s); }
inline string ansiId(const char* x) {return x?x:"";}
inline std::span<BYTE> resource(int id) {
    auto h=GetModuleHandleW(nullptr); auto rc=FindResourceW(h,MAKEINTRESOURCEW(id),RT_RCDATA);
    if(!rc) throw std::runtime_error("Brak zasobu "+std::to_string(id));
    return {static_cast<BYTE*>(LockResource(LoadResource(h,rc))),SizeofResource(h,rc)};
}
inline float sat(float x) {return clamp(x,0.f,1.f);}
inline float smooth(float x) {x=sat(x);return x*x*(3-2*x);}
inline float mix(float a,float b,float t) { return a+(b-a)*t; }
inline Color blend(Color a,Color b,float t) {
    t=sat(t); Color c=0;
    for(int k: {0,8,16}) c|=(Color)(mix(float((a>>k)&255),float((b>>k)&255),t)+.5f)<<k;
    return c;
}
struct Point {float x=0,y=0;};
struct Box {
    float x=0,y=0,w=0,h=0;
    float r() const {return x+w;} float b() const {return y+h;}
    float cx() const {return x+w*.5f;} float cy() const {return y+h*.5f;}
    bool has(float px,float py)const {return px>=x && px<r() && py>=y && py<b();}
    bool valid()const {return w>0&&h>0;}
    Box pad(float a,float v)const {return {x+a,y+v,w-2*a,h-2*v};}
    Box pad(float a)const {return pad(a,a);}
    Box move(float a,float v)const {return {x+a,y+v,w,h};}
    Box scale(float a)const {return {x*a,y*a,w*a,h*a};}
    Box center(float width,float height) const{return {cx()-width*.5f,cy()-height*.5f,width,height};}
    Box intersect(Box d) const {float X=max(x,d.x), Y=max(y,d.y);return {X,Y,max(0.f,min(r(),d.r())-X),max(0.f,min(b(),d.b())-Y)};}
    Box join(Box d) const {float X=min(x,d.x), Y=min(y,d.y);return {X,Y,max(r(),d.r())-X,max(b(),d.b())-Y};}
    D2D1_RECT_F rect() const {return {x,y,r(),b()};}
};
inline Box fitted(float width,float height,Box bounds) {
    float k=min(bounds.w/max(width,1.f),bounds.h/max(height,1.f));return bounds.center(width*k,height*k);
}
inline bool keyPressed(int v) {return (GetKeyState(v)&0x8000)!=0;}
inline wstring clipRead(HWND wnd) {
    wstring s; if(!OpenClipboard(wnd)) return s;
    if(HANDLE h=GetClipboardData(CF_UNICODETEXT)) if(auto p=(const wchar_t*)GlobalLock(h)) {
        s.assign(p,wcsnlen_s(p,min<size_t>(32768,GlobalSize(h)/sizeof(wchar_t))));GlobalUnlock(h);
    }
    CloseClipboard();return s;
}
inline void clipWrite(HWND wnd,wstring_view s) {
    if(s.empty()||!OpenClipboard(wnd)) return;
    if(auto h=GlobalAlloc(GMEM_MOVEABLE,(s.size()+1)*2)) {
        auto p=static_cast<wchar_t*>(GlobalLock(h));
        if(p) {memcpy(p,s.data(),s.size()*2);p[s.size()]=0;GlobalUnlock(h);EmptyClipboard();}
        if(!p||!SetClipboardData(CF_UNICODETEXT,h)) GlobalFree(h);
    }
    CloseClipboard();
}
