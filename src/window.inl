    void configure(const fs::path& data,bool test) {
        testing=test;now=lastActivity=ticks();
        knownVideo=known(FOLDERID_Videos);knownMusic=known(FOLDERID_Music);
        bool hasPrefs=prefs.load(data);
        if(test&&!hasPrefs)prefs.set(P::welcome,1);
        homeDir=prefs.directories.empty()?knownVideo:fs::path(prefs.directories[0]);
        systemAllowsMotion=test||systemMotion();systemUsesLight=!test&&systemLight();
        language::select(prefs[P::language]);
        initKeys();
        for(size_t i=0;i<toggles.size();++i)toggles[i].direct(float(prefs[P(i)]));
        barsMotion.direct(1);tabMotion.direct(1);testMotion.direct(1);sideMotion.direct(0);
    }
    void initialize(const fs::path &vlcPath,bool gpuTest=false) {
        // Direct3D and libVLC can initialize independently. Always join before
        // making either object available to the render loop or preview worker.
        std::exception_ptr failure;
        std::jthread loadEngine([&]{
            auto hr=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
            try{engine.init(wnd,testing,vlcPath);}catch(...){failure=std::current_exception();}
            if(SUCCEEDED(hr))CoUninitialize();
        });
        output=std::make_unique<Renderer>();output->init(wnd,offscreen,gpuTest);
        loadEngine.join();
        if(failure)std::rethrow_exception(failure);
        folders.launch(wnd);libraryReader.launch(wnd,WM_MEDIA_READY);thumbs.start(&engine,wnd);
        ready=true;
        resizeWindow();syncPalette();pinWindow();
        if(!prefs.session.empty()){queue.add(prefs.session);if(queue.count())queue.index=0;}
        if(!offscreen){
            DragAcceptFiles(wnd,TRUE);
            SetTimer(wnd,1,65,nullptr);
        }
    }
    void startView(const vector<wstring>& paths) {
        if(!paths.empty())loadPaths(paths,false,true);
        else if(!prefs[P::welcome])show(Panel::Onboard,screen().center(64,64));
    }
    void resize(int width,int height,float scale){
        if(!ready||width<=0||height<=0)return;
        float wanted=scale*prefs[P::uiScale]*.01f;
        dpi=mini?scale:max(.35f,min({wanted,width/636.f,height/416.f}));
        graphics().resize((unsigned)width,(unsigned)height,dpi);
        W=graphics().area().w;H=graphics().area().h;clipBox=screen();
        hits.clear();choice.clear();invalidate();
    }
    void resizeWindow(){
        if(!ready)return;
        if(offscreen){resize(graphics().width?int(graphics().width):1280,graphics().height?int(graphics().height):720,systemDpi);return;}
        if(!wnd||IsIconic(wnd))return;
        RECT rc{};GetClientRect(wnd,&rc);systemDpi=GetDpiForWindow(wnd)/96.f;
        resize(rc.right,rc.bottom,systemDpi);
    }
    void pinWindow(){
        bool pin=prefs[P::alwaysTop]||mini;
        if(wnd&&!offscreen)SetWindowPos(wnd,pin?HWND_TOPMOST:HWND_NOTOPMOST,0,0,0,0,SWP_NOACTIVATE|SWP_NOMOVE|SWP_NOSIZE);
        alwaysOnTop=pin;
    }
    MONITORINFO monitorInfo()const{
        MONITORINFO m{sizeof(m)};GetMonitorInfoW(MonitorFromWindow(wnd,MONITOR_DEFAULTTONEAREST),&m);return m;
    }
    void roundFrame(){
        if(!wnd||offscreen)return;
        DWORD on=1;
        DwmSetWindowAttribute(wnd,DWMWA_USE_IMMERSIVE_DARK_MODE,&on,sizeof(on));
        DWM_WINDOW_CORNER_PREFERENCE corner=fullscreen?DWMWCP_DONOTROUND:DWMWCP_ROUND;
        DwmSetWindowAttribute(wnd,DWMWA_WINDOW_CORNER_PREFERENCE,&corner,sizeof(corner));
        DWORD border=DWMWA_COLOR_NONE;DwmSetWindowAttribute(wnd,DWMWA_BORDER_COLOR,&border,sizeof(border));
    }
    void toggleFull(){
        if(mini)toggleMini();
        if(offscreen){fullscreen=!fullscreen;return;}
        if(!fullscreen){
            auto mon=monitorInfo().rcMonitor;
            GetWindowPlacement(wnd,&savedPlacement);savedStyle=GetWindowLongPtrW(wnd,GWL_STYLE);
            if(IsZoomed(wnd))ShowWindow(wnd,SW_RESTORE);
            fullscreen=true;
            SetWindowLongPtrW(wnd,GWL_STYLE,(savedStyle&~(WS_OVERLAPPEDWINDOW|WS_MAXIMIZE))|WS_POPUP|(testing?0:WS_VISIBLE));
            SetWindowPos(wnd,HWND_TOP,mon.left,mon.top,mon.right-mon.left,mon.bottom-mon.top,SWP_NOOWNERZORDER|SWP_FRAMECHANGED|SWP_NOACTIVATE);
        }else{
            fullscreen=false;SetWindowLongPtrW(wnd,GWL_STYLE,savedStyle&~WS_MAXIMIZE);
            if(testing)savedPlacement.showCmd=SW_HIDE;
            SetWindowPlacement(wnd,&savedPlacement);
            SetWindowPos(wnd,nullptr,0,0,0,0,SWP_NOMOVE|SWP_NOZORDER|SWP_NOSIZE|SWP_FRAMECHANGED|SWP_NOACTIVATE);
            barsMotion.toward(1,now,ms(180));barHidden=false;
        }
        forceBars=false;lastActivity=now;roundFrame();resizeWindow();
    }
    void toggleMini(){
        if(fullscreen)toggleFull();
        if(sideOpen){sideOpen=false;expanded=false;sideMotion.direct(0);}
        if(offscreen){mini=!mini;return;}
        if(!mini) {
            GetWindowPlacement(wnd,&savedPlacement);
            if(IsZoomed(wnd))ShowWindow(wnd,SW_RESTORE);
            GetWindowRect(wnd,&miniRestore);
            auto work=monitorInfo().rcWork;
            mini=true;
            int w=int(458*systemDpi),h=w*9/16;
            SetWindowPos(wnd,HWND_TOPMOST,work.right-w-26,work.bottom-h-26,w,h,SWP_NOACTIVATE);
        }else {
            mini=false;
            if(testing)savedPlacement.showCmd=SW_HIDE;
            SetWindowPlacement(wnd,&savedPlacement);
        }
        pinWindow();lastActivity=now;resizeWindow();
    }
    void save() {
        if(prefs.dir.empty())return;
        if(!offscreen&&wnd&&prefs[P::rememberSize]){
            WINDOWPLACEMENT wp{sizeof(wp)};
            if(fullscreen||mini)wp=savedPlacement;else GetWindowPlacement(wnd,&wp);
            auto r=wp.rcNormalPosition;
            if(r.right>r.left&&r.bottom>r.top){
                prefs.set(P::winW,int(std::round((r.right-r.left)/systemDpi)));
                prefs.set(P::winH,int(std::round((r.bottom-r.top)/systemDpi)));
            }
            prefs.set(P::maximize,wp.showCmd==SW_SHOWMAXIMIZED);
        }else if(!prefs[P::rememberSize]){prefs.set(P::winW,1280);prefs.set(P::winH,720);prefs.set(P::maximize,0);}
        if(prefs[P::restoreQueue])prefs.session=queue.paths();
        if(!prefs.save())notify(tr(L"Could not save settings."),true);
        else saveKeys();
        shouldSave=false;saveAt=0;
    }
    void shutdown() {
        if(ending)return;
        ending=true;
        if(ready){
            if(wnd)KillTimer(wnd,1);
            if(!testing){remember();save();}
            ready=false;
            thumbs.finish();exportJob.stop();
            engine.shutdown();output.reset();
            if(wnd&&!offscreen)SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
    void onTimer(){
        if(!ready)return;
        poll();lastPoll=now;
        if(wnd&&!offscreen&&IsIconic(wnd))return;
        bool shouldHide=(fullscreen||prefs[P::idleBars])&&!forceBars&&running&&ui.panel==Panel::None&&!sideOpen&&!pressed.key&&
            now-lastActivity>prefs[P::hideTime]*100.;
        if(shouldHide!=barHidden){
            barHidden=shouldHide;barsMotion.toward(shouldHide?0.f:1.f,now,ms(215));invalidate();
            if(wnd&&!offscreen&&mouseInside)SetCursor(barHidden?nullptr:LoadCursorW(nullptr,IDC_ARROW));
        }
        if(!sideOpen&&!sideMotion.running(now))expanded=false;
        if(!message.empty()&&now>=messageEnd){message.clear();invalidate();}
        if(!ui.motion.running(now)&&ui.closing){ui={};invalidate();}
        if(now-lastRender>45&&(active()&&(!graphics().frame||opening)||exportJob.active()||ui.panel==Panel::Info||
                edit!=Field::None||(!message.empty()&&messageEnd-now<220)||
                (now-tipAt>=600&&now-tipAt<720)||(mini&&now-lastActivity>2050&&now-lastActivity<2230)))invalidate();
        if(animating)invalidate();
    }
    void paintWindow(){
        if(!ready||!wnd||IsIconic(wnd))return;
        if(now-lastPoll>62){poll();lastPoll=now;}
        try{render();}
        catch(const std::exception&){
            // A driver reset invalidates all D2D bitmaps and the flip chain.
            output.reset();hoverPicture={};cache.clear();thumbs.cancel();
            output=std::make_unique<Renderer>();output->init(wnd,false,true);resizeWindow();render();
        }
        if(animating&&!framePosted&&IsWindowVisible(wnd)){
            framePosted=true;PostMessageW(wnd,WM_FRAME_TICK,0,0);
        }
    }
    LRESULT hitTest(LPARAM lp){
        POINT pt{GET_X_LPARAM(lp),GET_Y_LPARAM(lp)};ScreenToClient(wnd,&pt);
        float x=pt.x/dpi,y=pt.y/dpi;
        if(!fullscreen&&!IsZoomed(wnd)){
            float edge=5*systemDpi/dpi;
            bool l=x<edge,r=x>=W-edge,t=y<edge,bt=y>=H-edge;
            if(t)return l?HTTOPLEFT:r?HTTOPRIGHT:HTTOP;
            if(bt)return l?HTBOTTOMLEFT:r?HTBOTTOMRIGHT:HTBOTTOM;
            if(l)return HTLEFT;if(r)return HTRIGHT;
        }
        if(!fullscreen&&!isModal(ui.panel)&&!choice.shown()){
            auto item=findHit(x,y);
            if(!mini&&topBox.has(x,y)&&!item.key)return HTCAPTION;
            if(mini&&item.key.a==A::Video&&y<min(55.f,H*.22f)&&x>44&&x<W-44)return HTCAPTION;
        }
        return HTCLIENT;
    }
    LRESULT msg(UINT messageId,WPARAM wp,LPARAM lp) {
        now=ticks();
        switch(messageId){
            case WM_WINDOWPOSCHANGING:
                if(testing&&lp)reinterpret_cast<WINDOWPOS*>(lp)->flags&=~SWP_SHOWWINDOW;
                break;
            case WM_NCCALCSIZE:
                if(wp&&!fullscreen&&IsZoomed(wnd)){
                    auto nc=reinterpret_cast<NCCALCSIZE_PARAMS*>(lp);
                    nc->rgrc[0]=monitorInfo().rcWork;
                }
                return 0;
            case WM_NCHITTEST:if(ready)return hitTest(lp);break;
            case WM_GETMINMAXINFO:{
                auto m=reinterpret_cast<MINMAXINFO*>(lp);
                float scale=wnd?GetDpiForWindow(wnd)/96.f:1.f;
                m->ptMinTrackSize={LONG((mini?300:640)*scale),LONG((mini?169:420)*scale)};
                return 0;
            }
            case WM_ERASEBKGND:return 1;
            case WM_SIZE:
                if(ready){
                    if(wp==SIZE_MINIMIZED){
                        if(running&&prefs[P::pauseMin]){minimizedPause=true;engine.pause(true);}
                    }else{
                        if(minimizedPause){minimizedPause=false;engine.pause(false);}
                        resizeWindow();
                    }
                }
                return 0;
            case WM_DPICHANGED:{
                auto rect=reinterpret_cast<RECT*>(lp);
                SetWindowPos(wnd,nullptr,rect->left,rect->top,rect->right-rect->left,rect->bottom-rect->top,SWP_NOZORDER|SWP_NOACTIVATE);
                resizeWindow();return 0;
            }
            case WM_SETTINGCHANGE:systemAllowsMotion=systemMotion();systemUsesLight=systemLight();invalidate();return 0;
            case WM_TIMER:if(wp==1)onTimer();return 0;
            case WM_FRAME_TICK:framePosted=false;if(ready&&animating&&!IsIconic(wnd))invalidate();return 0;
            case WM_NEW_FRAME:if(ready&&!IsIconic(wnd))invalidate();return 0;
            case WM_BROWSER_READY:if(ready)if(auto result=folders.poll()){browser.receive(std::move(*result),input(Field::Filter).text);invalidate();}return 0;
            case WM_MEDIA_READY:
                if(ready)if(auto result=libraryReader.poll())readDirectory(std::move(*result));return 0;
            case WM_META_READY:if(ready)pollThumbnails();return 0;
            case WM_VLC_NOTICE:if(ready&&!engine.takeNotice().empty())notify(tr(L"VLC could not open this source."),true);return 0;
            case WM_PAINT:{
                PAINTSTRUCT p{};BeginPaint(wnd,&p);
                try{if(ready&&!offscreen)paintWindow();}
                catch(...){EndPaint(wnd,&p);throw;}
                EndPaint(wnd,&p);return 0;
            }
            case WM_MOUSEMOVE:
                if(!ready)break;
                if(!mouseInside){TRACKMOUSEEVENT m{sizeof(m),TME_LEAVE,wnd,0};TrackMouseEvent(&m);mouseInside=true;}
                mouseMove(GET_X_LPARAM(lp)/dpi,GET_Y_LPARAM(lp)/dpi);return 0;
            case WM_MOUSELEAVE:mouseInside=false;changeHot({});mx=my=-100;return 0;
            case WM_SETCURSOR:
                if(LOWORD(lp)==HTCLIENT&&ready){
                    auto pointer=hot.a==A::Edit?IDC_IBEAM:hot.a==A::Drag?IDC_SIZEALL:!hot||hot.a==A::Video||hot.a==A::Background?IDC_ARROW:IDC_HAND;
                    SetCursor(barHidden?nullptr:LoadCursorW(nullptr,pointer));return TRUE;
                }break;
            case WM_LBUTTONDOWN:case WM_LBUTTONDBLCLK:
                if(ready)mouseDown(GET_X_LPARAM(lp)/dpi,GET_Y_LPARAM(lp)/dpi,wp&MK_CONTROL,wp&MK_SHIFT,messageId==WM_LBUTTONDBLCLK);return 0;
            case WM_LBUTTONUP:if(ready)mouseUp(GET_X_LPARAM(lp)/dpi,GET_Y_LPARAM(lp)/dpi,wp&MK_CONTROL,wp&MK_SHIFT);return 0;
            case WM_CAPTURECHANGED:pressed={};dragging=false;invalidate();return 0;
            case WM_RBUTTONUP:if(ready&&!isModal(ui.panel))togglePopup(Panel::Menu,{GET_X_LPARAM(lp)/dpi,GET_Y_LPARAM(lp)/dpi,1,1});return 0;
            case WM_MOUSEWHEEL:{
                POINT pt{GET_X_LPARAM(lp),GET_Y_LPARAM(lp)};ScreenToClient(wnd,&pt);
                if(ready)wheel(GET_WHEEL_DELTA_WPARAM(wp),pt.x/dpi,pt.y/dpi,(GET_KEYSTATE_WPARAM(wp)&MK_CONTROL)!=0);return 0;
            }
            case WM_XBUTTONUP:
                if(ui.panel==Panel::Browse)act(GET_XBUTTON_WPARAM(wp)==XBUTTON1?A::PrevDir:A::NextDir);
                else if(sideOpen)act(GET_XBUTTON_WPARAM(wp)==XBUTTON1?A::SideBack:A::SideNext);
                return TRUE;
            case WM_KEYDOWN:case WM_SYSKEYDOWN:
                if(wp==VK_F4&&keyPressed(VK_MENU))break;
                if(ready&&keyDown((int)wp,keyPressed(VK_CONTROL),keyPressed(VK_SHIFT),keyPressed(VK_MENU),(lp&(1LL<<30))!=0))return 0;
                break;
            case WM_CHAR:if(ready)typeChar(wchar_t(wp));return 0;
            case WM_SYSCOMMAND:if((wp&0xfff0)==SC_KEYMENU)return 0;break;
            case WM_DROPFILES:{
                HDROP drop=(HDROP)wp;UINT count=DragQueryFileW(drop,0xffffffff,nullptr,0);vector<wstring> list;
                for(UINT i=0;i<count&&i<30000;++i){
                    auto n=DragQueryFileW(drop,i,nullptr,0);wstring file(n+1,L'\0');DragQueryFileW(drop,i,file.data(),n+1);file.resize(n);list.push_back(std::move(file));
                }
                DragFinish(drop);if(ready)onDrop(list,keyPressed(VK_CONTROL));return 0;
            }
            case WM_CLOSE:shutDown();return 0;
            case WM_DESTROY:shutdown();PostQuitMessage(0);return 0;
        }
        return DefWindowProcW(wnd,messageId,wp,lp);
    }
