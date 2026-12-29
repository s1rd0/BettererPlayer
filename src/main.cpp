#include "player.h"
#ifdef BETTERER_DIAGNOSTICS
#include "../tests/verify.h"
#endif

namespace {
constexpr wchar_t windowClass[]=L"BettererPlayer.Native.Window";
struct Args {
    fs::path vlcPath,out,sample;
    vector<wstring> paths;
    bool test=false,warp=false,smoke=false,showOnboarding=false,checkRuntime=false;
    Args() {
        int count=0;auto args=CommandLineToArgvW(GetCommandLineW(),&count);
        if(!args)return;
        for(int i=1;i<count;i++){
            wstring token=args[i];
#ifdef BETTERER_DIAGNOSTICS
            if(token==L"--verify"&&i+1<count){test=true;out=fs::absolute(args[++i]);}
            else if(token==L"--window-test"&&i+1<count){test=true;smoke=true;out=fs::absolute(args[++i]);}
            else if(token==L"--sample"&&i+1<count)sample=fs::absolute(args[++i]);
            else
#endif
            if(token==L"--check-runtime"){
                checkRuntime=true;
                if(i+1<count)sample=args[++i];
            }
            else if(token==L"--vlc-dir"&&i+1<count)vlcPath=fs::absolute(args[++i]);
            else if(token==L"--warp")warp=true;
            else if(token==L"--welcome")showOnboarding=true;
            else if(!token.starts_with(L"--"))paths.push_back(token);
        }
        LocalFree(args);
        if(test)fs::create_directories(out);
    }
};
LRESULT CALLBACK windowProc(HWND wnd,UINT msg,WPARAM wp,LPARAM lp) noexcept {
    auto* player=reinterpret_cast<Player*>(GetWindowLongPtrW(wnd,GWLP_USERDATA));
    if(msg==WM_NCCREATE) {
        auto cs=reinterpret_cast<CREATESTRUCTW*>(lp);
        player=static_cast<Player*>(cs->lpCreateParams);
        player->wnd=wnd;
        SetWindowLongPtrW(wnd,GWLP_USERDATA,reinterpret_cast<LONG_PTR>(player));
    }
    if(!player)return DefWindowProcW(wnd,msg,wp,lp);
    try{return player->msg(msg,wp,lp);}
    catch(const std::exception& e){
        if(!player->ending){
            player->ending=true;
            if(player->testing)std::ofstream(player->testFolder/L"failure.txt")<<e.what();
            else MessageBoxW(wnd,(tr(L"The player could not continue.\n")+wide(e.what())).c_str(),Title,MB_OK|MB_ICONERROR);
        }
        PostQuitMessage(2);return 0;
    }
}
// Smoke-test the actual release executable without a window, audio device,
// network source or user profile. The input must be a local video.
int checkRuntime(const fs::path& sample) {
    std::error_code ec;
    if(sample.empty()||!fs::is_regular_file(sample,ec))return 2;
    Engine engine;engine.init(nullptr,true);
    Settings options;options.set(P::allowNetwork,0);
    if(!engine.open(fs::absolute(sample).wstring(),options))return 4;
    auto start=ticks();
    while(!engine.frames->pending&&ticks()-start<8000){
        if(engine.state()==libvlc_Error)return 4;
        std::this_thread::sleep_for(std::chrono::milliseconds(3));
    }
    if(!engine.frames->consume())return 4;
    auto output=GetModuleHandleW(L"libvmem_plugin.dll");
    auto expected=engine.api.directory/L"plugins"/L"video_output"/L"libvmem_plugin.dll";
    return output&&fs::equivalent(modulePath(output),expected,ec)?0:5;
}
int run(HINSTANCE instance,const Args& args){
    if(args.checkRuntime)return checkRuntime(args.sample);
    auto app=std::make_unique<Player>();
    app->offscreen=args.test&&!args.smoke;
    app->testFolder=args.out;
    app->configure(args.test?args.out/L"test-data":known(FOLDERID_LocalAppData)/L"BettererPlayer",args.test);
#ifdef BETTERER_DIAGNOSTICS
    if(app->offscreen){
        app->initialize(args.vlcPath,args.warp);
        int result=verify(*app,args.out,args.sample);
        app->shutdown();return result;
    }
#endif
    WNDCLASSEXW wc{};wc.cbSize=sizeof(wc);wc.style=CS_DBLCLKS;wc.hInstance=instance;
    wc.lpfnWndProc=windowProc;wc.hIcon=LoadIconW(instance,MAKEINTRESOURCEW(1));wc.hIconSm=wc.hIcon;
    wc.hCursor=LoadCursorW(nullptr,IDC_ARROW);wc.lpszClassName=windowClass;
    if(!RegisterClassExW(&wc))throw std::runtime_error("RegisterClassExW");
    RECT work{};SystemParametersInfoW(SPI_GETWORKAREA,0,&work,0);
    float scale=GetDpiForSystem()/96.f;
    int w=min(int(app->prefs[P::winW]*scale),int(work.right-work.left-20));
    int h=min(int(app->prefs[P::winH]*scale),int(work.bottom-work.top-20));
    auto wnd=CreateWindowExW(WS_EX_APPWINDOW,windowClass,Title,WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,
        work.left+(work.right-work.left-w)/2,work.top+(work.bottom-work.top-h)/2,w,h,nullptr,nullptr,instance,app.get());
    if(!wnd)throw std::runtime_error("CreateWindowExW");
    app->roundFrame();
    SetWindowPos(wnd,nullptr,0,0,0,0,SWP_NOMOVE|SWP_NOZORDER|SWP_NOSIZE|SWP_FRAMECHANGED|SWP_NOACTIVATE);
    app->initialize(args.vlcPath,args.warp);
#ifdef BETTERER_DIAGNOSTICS
    if(args.smoke){
        int result=verifyWindow(*app,args.out,args.sample);
        DestroyWindow(wnd);return result;
    }
#endif
    if(args.showOnboarding)app->prefs.set(P::welcome,0);
    app->startView(args.paths);
    if(!IsWindowVisible(wnd))ShowWindow(wnd,app->prefs[P::maximize]?SW_SHOWMAXIMIZED:SW_SHOWNORMAL);
    UpdateWindow(wnd);
    MSG msg{};
    while(GetMessageW(&msg,nullptr,0,0)>0){
        TranslateMessage(&msg);DispatchMessageW(&msg);
    }
    app->shutdown();
    return int(msg.wParam);
}
}
int WINAPI wWinMain(HINSTANCE instance,HINSTANCE,PWSTR,int){
    auto com=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED);
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32|LOAD_LIBRARY_SEARCH_USER_DIRS);
    int status=1;
    try{
        Args args;
        try{status=run(instance,args);}
        catch(const std::exception &e){
            if(args.checkRuntime)status=3;
            else if(args.test)std::ofstream(args.out/L"failure.txt")<<e.what();
            else MessageBoxW(nullptr,(tr(L"The player could not start.\n\n")+wide(e.what())).c_str(),Title,MB_OK|MB_ICONERROR);
        }
    }catch(...){status=2;}
    if(SUCCEEDED(com))CoUninitialize();
    return status;
}
