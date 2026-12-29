    void cat(Box b) {
        auto& g=graphics();
        Color white=0xffffff,gray=0xe0e0e0,black=0x060606,blush=0xffd5e0;
        float px=b.w/17.f;
        auto rect=[&](int x,int y,int w,int h,Color c) {
            float l=std::round((b.x+x*px)*dpi)/dpi;
            float top=std::round((b.y+y*px)*dpi)/dpi;
            float r=std::round((b.x+(x+w)*px)*dpi)/dpi;
            float bottom=std::round((b.y+(y+h)*px)*dpi)/dpi;
            g.raw({l,top,r-l,bottom-top},c);
        };
        rect(1,2,12,4,gray);rect(2,6,10,2,gray);rect(3,8,8,1,gray);
        rect(1,0,1,1,white);rect(1,1,1,1,gray);rect(2,1,1,1,white);rect(3,2,6,1,white);
        rect(12,0,1,1,white);rect(12,1,1,1,gray);rect(11,1,1,1,white);rect(10,2,1,1,white);
        rect(0,4,2,1,black);rect(0,6,2,1,black);rect(12,4,2,1,black);rect(12,6,2,1,black);
        rect(3,4,1,1,black);rect(8,4,1,1,black);rect(2,5,2,1,blush);rect(8,5,2,1,blush);
        rect(5,6,1,1,black);rect(4,7,1,1,black);rect(6,7,1,1,black);
        rect(4,9,6,8,gray);rect(9,9,1,2,white);rect(10,11,1,6,gray);rect(11,12,1,5,gray);
        rect(12,13,2,3,gray);rect(12,16,1,1,gray);
        rect(4,12,1,5,white);rect(3,16,1,1,white);rect(7,12,1,5,white);rect(6,16,1,1,white);
        rect(9,15,1,2,white);rect(10,14,1,1,white);
        rect(14,9,1,1,white);rect(15,10,1,1,white);rect(16,11,1,2,white);rect(14,13,2,1,white);
    }
    void cone(Box b,Color tone) {
        auto& g=graphics();
        auto pt=[&](float x,float y){return Point{b.x+x*b.w,b.y+y*b.h};};
        g.poly({pt(.446f,.045f),pt(.56f,.045f),pt(.60f,.18f),pt(.40f,.18f)},tone);
        g.dot(b.cx(),b.y+b.h*.053f,b.w*.056f,tone);
        g.poly({pt(.342f,.33f),pt(.50f,.355f),pt(.658f,.33f),pt(.724f,.495f),pt(.5f,.544f),pt(.276f,.495f)},tone);
        g.poly({pt(.222f,.641f),pt(.50f,.716f),pt(.778f,.641f),pt(.858f,.867f),pt(.142f,.867f)},tone);
        g.fill({b.x+b.w*.074f,b.y+b.h*.812f,b.w*.852f,b.h*.13f},tone,b.h*.035f);
    }
    void idle(Box b,bool rounded=true) {
        auto& g=graphics();
        float base=b.h*.755f;
        g.raw(b,0x2b2a28,rounded?9.f:0);
        g.gradient({b.x,b.y+base,b.w,b.h-base},0x252422,0x2b2a28);
        float size=min(b.w*.38f,b.h*.415f);
        cat({b.cx()-size*.5f,b.y+base-size,size,size});
    }
    void audioView(Box b){
        auto& g=graphics();
        g.fill(b,0x141414,9);
        float side=min(245.f,min(b.w*.55f,b.h*.54f));
        Box disc=b.center(side,side).move(0,-32);
        g.shadow(disc,12);
        g.gradient(disc,blend(0x171717,accent,.37f),blend(0x070707,accent,.12f),12);
        for(int i=1;i<=5;i++)g.ring(disc.cx(),disc.cy(),side*(.36f+i*.014f),0xffffff,.8f,.08f);
        g.dot(disc.cx(),disc.cy(),side*.26f,0x171717,.9f);
        g.glyph(0xe8d6,disc,side*.195f,accent);
        auto title=info.title.empty()?fileTitle():info.title;
        g.text(title,{b.x+16,disc.b()+14,b.w-32,29},19,0xe3e3e3,Center,600);
        wstring details=info.artist;
        if(!info.album.empty())details+=(details.empty()?L"":L"   ·   ")+info.album;
        if(details.empty()&&info.sampleRate)details=info.audioCodec+L"   ·   "+number(info.sampleRate/1000.,1)+L" kHz";
        g.text(details,{b.x+16,disc.b()+44,b.w-32,24},14,0xa0a0a0,Center);
    }
    void movie(Box b,bool small=false) {
        auto& g=graphics();
        if(!b.valid())return;
        if(error&&!small){
            g.fill(b,0x161616,9);
            g.glyph(0xe7ba,b.center(50,50).move(0,-55),34,accent);
            g.text(errorDetail,b.center(b.w-30,32).move(0,-3),16,0xd5d5d5,Center);
            button({A::Browse,int(Purpose::Media)},b.center(165,36).move(0,54),tr(L"Open another file"),true);return;
        }
        if(!active()||!current()) {idle(b,!small);return;}
        if(!g.frame){
            if(!opening&&current()&&(current()->type==FileType::Sound||(!info.w&&info.channels)))audioView(b);
            else {g.raw(b,0x090909);if(!small)g.text(tr(L"Opening…"),b,15,0x9b9b9b,Center);}
            return;
        }
        auto dims=g.frame->GetPixelSize();
        float w=float(dims.width)*info.sar,h=float(dims.height);
        if(!std::isfinite(w)||w<=0)w=float(dims.width);
        if(prefs[P::fit]==2)w=h*16/9;
        if(prefs[P::fit]==3)w=h*4/3;
        bool rotate=prefs[P::rotate]%2!=0;
        Box target=rotate?b.center(b.h,b.w):b;
        auto outputRect=fitted(w,h,target);
        if(prefs[P::fit]==1){float f=max(target.w/w,target.h/h);outputRect=target.center(w*f,h*f);}
        if(prefs[P::fit]==4)outputRect=target;
        float mag=prefs[P::zoom]*.01f;
        outputRect=target.center(outputRect.w*mag,outputRect.h*mag);
        push(b);g.raw(b,0);
        auto at=D2D1::Point2F(b.cx(),b.cy());
        auto m=D2D1::Matrix3x2F::Scale(prefs[P::flip]==1?-1.f:1.f,prefs[P::flip]==2?-1.f:1.f,at)
              *D2D1::Matrix3x2F::Rotation(prefs[P::rotate]*90.f,at)*D2D1::Matrix3x2F::Scale(dpi,dpi);
        g.dc->SetTransform(m);
        g.image(g.frame.Get(),outputRect);
        g.dc->SetTransform(D2D1::Matrix3x2F::Scale(dpi,dpi));pop();
    }
    void topBar(Box b) {
        auto& g=graphics();
        g.fill(b,0x1b1b1b);float y=b.y+6;
        g.icon("title-logo",{13,y,24,28});
        hit(A::About,{8,y,33,28},tr(L"About"));
        menuRoot={51,y,28,28};
        iconButton(A::ToggleMenu,menuRoot,"menu",L"Menu   ·   Alt + M",ui.panel==Panel::Menu);
        iconButton(A::Sidebar,{89,y,28,28},"sidebar",tr(L"Library   ·   Ctrl + B"),sideOpen);
        vertical({126,b.y+11,1,18});
        float fw=clamp(W*.32f-135,86.f,155.f);
        Box folder{137,y,max(30.f,fw),28};
        float k=react(A::Folder,folder,tr(L"Open file   ·   Ctrl + O"));
        g.icon("folder",{137,y,28,28},1,1,k>0?blend(0x939393,0xffffff,k):0);
        auto parent=homeDir;
        if(current()&&!isURL(current()->path))parent=fs::path(current()->path).parent_path();
        auto name=parent==knownVideo?tr(L"Videos"):parent==knownMusic?tr(L"Music"):parent.filename().wstring();
        if(name.empty())name=tr(L"Videos");
        g.text(name,{169,y,fw-36,28},14,blend(0x909090,0xe5e5e5,k));
        float tw=W-2*max(210.f,folder.r()+17);
        if(tw>60)g.text(fileTitle(),b.center(tw,32),14,0x989898,Center);
        float x=b.r()-150;
        iconButton(A::Minimize,{x,y-1,36,30},"minimize",tr(L"Minimize"));
        iconButton(A::Maximize,{x+36,y-1,36,30},"maximize",fullscreen||(!offscreen&&IsZoomed(wnd))?tr(L"Restore"):tr(L"Maximize"));
        iconButton(A::Fullscreen,{x+72,y-1,36,30},"fullscreen",tr(L"Full screen   ·   F"),fullscreen);
        iconButton(A::Close,{x+108,y-1,36,30},"close",tr(L"Close   ·   Alt + F4"));
    }
    void playButton(Box b) {
        auto& g=graphics();float h=hover(A::Play);
        hit(A::Play,b,playing()?tr(L"Pause   ·   Space"):tr(L"Play   ·   Space"));
        if(pressed.key.a==A::Play)b=b.pad(1);
        Color c=playing()?0x6a6a6a:accent;
        if(!h&&!pressed.key&&accent==0xd37918&&!g.light)g.icon(playing()?"pause":"play",b);
        else{
            g.fill(b,blend(c,0xffffff,h*.14f),6);
            float x=b.cx(),y=b.cy();
            if(playing()){g.raw({x-5,y-6,3,12},0x151515,1);g.raw({x+2,y-6,3,12},0x151515,1);}
            else {bool l=g.light;g.light=false;g.poly({{x-4,y-7},{x+6,y},{x-4,y+7}},0x121212);g.light=l;}
        }
        if(prefs[P::sheen]&&h>0&&glassEnabled())g.gradient(b,0xfff9ea,0xfff9ea,6,.16f*h,0);
    }
    void timeline(Box b){
        auto& g=graphics();
        bool available=duration>0&&active();
        hit(A::Seek,b);
        float v=available?sat(float(double(displayTime)/duration)):0;
        Box rail=b.center(b.w,28);g.fill(rail,0x090909,6);
        float width=rail.w-12.f;
        if(width<0)return;
        auto x=[&](i64 t){return rail.x+6+width*sat(float(double(t)/max<i64>(1,duration)));};
        float cursor=rail.x+6+width*v;
        g.fill({rail.x+2,rail.y+2,cursor-rail.x+2,24},accent==0xd37918&&!light()?0x371f06:blend(0x0b0b0b,accent,.24f),4);
        if(aTime>=0){
            if(bTime>0)g.fill({x(aTime),rail.y+3,x(bTime)-x(aTime),22},accent,2,.34f);
            g.fill({x(aTime)-1,rail.y+3,2,22},accent);
            if(bTime>0)g.fill({x(bTime)-1,rail.y+3,2,22},accent);
        }
        if(current())for(auto& bookmark:current()->marks)g.dot(x(bookmark.time),rail.y+6,2.1f,0xefefef,.78f);
        if(hot.a==A::Seek&&available)g.fill({mx-1,rail.y+2,2,24},0xf5f5f5,1,.4f);
        Box knob{cursor-4,rail.y+2,8,24};
        g.fill(knob,accent,4,available?1:.6f);
        if(prefs[P::sheen]&&glassEnabled()&&hot.a==A::Seek)g.gradient(knob,0xfff9ea,0xfff9ea,4,.34f,0);
    }
    void volumeBar(Box b){
        auto& g=graphics();hit(A::Volume,b);
        int cap=prefs[P::boost]?200:100,v=prefs[P::mute]?0:prefs[P::volume];
        g.icon("volume0",b);
        float frac=sat(float(v)/cap);
        float x=b.x+2,width=85.f*frac,hh=4+frac*8;
        Color c=frac<.4f?blend(0x8fb20c,0xbed00a,frac/.4f):frac<.75f?blend(0xbed00a,0xe3a822,(frac-.4f)/.35f):blend(0xe3a822,0xe04d2c,(frac-.75f)*4);
        if(v>0)g.poly({{x,b.cy()-4},{x+width,b.cy()-hh},{x+width,b.cy()+hh},{x,b.cy()+4}},c);
        if(hot.a==A::Volume||pressed.key.a==A::Volume){
            Box tip=b.center(91,34).move(0,-46);g.shadow(tip,6);g.fill(tip,0x111111,6);g.text(to_wstring(v)+L" %",tip,14,0xe3e3e3,Center);
        }
    }
    void bottomBar(Box b){
        auto& g=graphics();g.fill(b,0x1b1b1b);
        float y=b.cy()-14;bool narrow=W<820;
        float x=narrow?8.f:20.f;
        iconButton(A::Prev,{x,y,30,28},"prev",tr(L"Previous   ·   P"));x+=38;
        playButton({x,y,54,28});x+=62;
        iconButton(A::Next,{x,y,30,28},"next",tr(L"Next   ·   N"));x+=narrow?36:50;
        float right=W-(narrow?8.f:20.f);
        queueRoot={right-30,b.cy()-16,30,32};
        float gap=narrow?35.f:42.f;
        gearRoot=queueRoot.move(-gap-8,0);tracksRoot=gearRoot.move(-gap,0);Box audio=tracksRoot.move(-gap,0);
        iconButton(A::Queue,queueRoot,"playlist",tr(L"Queue   ·   Ctrl + L"),ui.panel==Panel::Queue);
        iconButton(A::Gear,gearRoot,"settings",tr(L"Quick settings"),ui.panel==Panel::Quick);
        iconButton(A::Subtitles,tracksRoot,"subtitles",tr(L"Subtitles   ·   V"),ui.panel==Panel::Tracks&&ui.tab==2);
        iconButton(A::Sound,audio,"audio",tr(L"Audio tracks   ·   B"),ui.panel==Panel::Tracks&&ui.tab==1);
        right=audio.x-(narrow?10.f:20.f);
        if(W>=725){volumeBar({right-89,y,89,28});right-=97;}
        iconButton(A::Mute,{right-24,y-1,24,30},prefs[P::mute]||!prefs[P::volume]?"mute":"unmute",tr(L"Mute   ·   M"),prefs[P::mute]);
        right-=narrow?30:44;
        bool hour=duration>=3600000||!narrow;
        float timeWidth=narrow&&!hour?42.f:68.f;
        Box start{x,y,timeWidth,28};
        hit(A::Time,start,tr(L"Jump to time   ·   Ctrl + T"));
        g.text(timestamp(displayTime,hour),start,narrow?12.f:14.f,0x9b9b9b,Center);
        x+=timeWidth+8;
        if(right-x>150){
            auto label=(prefs[P::remaining]&&duration>0?L"−"+timestamp(max<i64>(0,duration-displayTime),hour):timestamp(duration,hour));
            Box end{right-timeWidth-5,y,timeWidth+6,28};
            hit(A::Duration,end,tr(L"Toggle duration and time remaining"));g.text(label,end,narrow?12.f:14.f,0x9b9b9b,Center);
            right=end.x-8;
        }
        seekBox={x,y-3,max(14.f,right-x),34};timeline(seekBox);
    }
    void previewTip() {
        if((hot.a!=A::Seek&&pressed.key.a!=A::Seek)||duration<=0||ui.panel!=Panel::None||!current())return;
        auto& g=graphics();
        auto time=i64(sat((mx-seekBox.x-6)/max(1.f,seekBox.w-12))*duration);
        int target=int(min<i64>(INT_MAX,time/200*200));
        if(hoverMs!=target){hoverMs=target;hoverAt=now;}
        bool image=prefs[P::timelinePreview]&&hoverPicture.bmp&&current()->type==FileType::Video;
        float w=image?266.f:109.f,h=image?183.f:39.f;
        Box b{clamp(mx-w/2,10.f,W-w-10),seekBox.y-h-16,w,h};
        g.shadow(b,9);g.fill(b,0x151515,9);g.stroke(b,0x303030,9);
        if(image){
            Box inner{b.x+8,b.y+8,b.w-16,141};
            g.raw(inner,0x000000,3);
            float aspect=info.h?float(info.w)*info.sar/info.h:16.f/9;
            g.image(hoverPicture.bmp.Get(),fitted(aspect,1,inner));
        }
        g.text(timestamp(time,true),{b.x,b.b()-(image?34:39),w,image?34.f:39.f},14,0xd3d3d3,Center);
    }
    void miniControls(Box b,bool external) {
        auto& g=graphics();g.raw(b,0,3,.44f);
        Box cross{b.x+4,b.y+4,29,29};
        glyphButton(A::MiniClose,cross,0xe711,tr(L"Close mini player"),13);
        glyphButton(A::MiniMode,{b.r()-34,b.y+4,30,30},0xe8a7,external?tr(L"Restore"):tr(L"Mini player"),15);
        iconButton(A::Prev,b.center(35,35).move(-60,0),"prev",tr(L"Previous"));
        playButton(b.center(54,28));
        iconButton(A::Next,b.center(35,35).move(60,0),"next",tr(L"Next item"));
    }
    void paintMain(bool includeSide) {
        auto& g=graphics();g.clear(0x1b1b1b);
        if(mini){
            videoBox=screen();hit(A::Video,videoBox,{},false);movie(videoBox,true);
            if(now-lastActivity<2100||paused||!active())miniControls(videoBox,true);
            if(duration>0)g.fill({0,H-3,W*sat(float(double(displayTime)/duration)),3},accent);
            return;
        }
        float top=40*barValue,bottom=54*barValue;
        topBox={0,top-40,W,40};bottomBox={0,H-bottom,W,54};contentBox={0,top,W,max(0.f,H-top-bottom)};
        float gutter=active()?0.f:10*barValue;
        videoBox=contentBox.pad(gutter,0);
        if(fullscreen&&active())videoBox=screen();
        if(expanded&&includeSide)g.fill(contentBox,0x0e0e0e);
        else {
            hit(A::Video,videoBox,{},false);movie(videoBox);
            if(active()&&!fullscreen&&barValue>0) {
                float extent=10*barValue;
                g.raw({0,videoBox.y,extent,videoBox.h},0x000000,0,.03f);
            }
        }
        if(includeSide)drawLibrary();
        if(barValue>0){
            topBar(topBox);
            if(!(includeSide&&expanded))bottomBar(bottomBox);
        }
        if(!includeSide||!expanded)previewTip();
    }
    void drawChrome(Box b,wstring_view title,bool closeVisible=true,bool lite=false){
        auto& g=graphics();g.shadow(b,12);
        g.fill(b,lite?0x191919:0x0e0e0e,12);
        g.fill({b.x,b.y,b.w,50},0x090909,12);
        g.fill({b.x,b.y+28,b.w,22},0x090909);
        g.text(title,{b.x+19,b.y,b.w-75,50},16,0xd8d8d8);
        if(closeVisible)glyphButton(A::ClosePanel,{b.r()-42,b.y+8,34,34},0xe711,tr(L"Close   ·   Esc"),15);
        g.stroke(b,0x282828,12,.5f);
    }
    Box panelBounds(Panel p){
        auto center=[&](float w,float h){return screen().center(min(w,W-24),min(h,H-24));};
        auto popover=[&](float h){float height=min(h,max(190.f,H-40-54-32));float w=min(400.f,W-40);return Box{W-w-20,H-54-20-height,w,height};};
        switch(p){
            case Panel::Menu:{
                float h=min(588.f,H-62);
                float left=clamp(ui.anchor.x,9.f,max(9.f,W-385));
                float y=clamp(ui.anchor.b()+7,7.f,max(7.f,H-h-9));
                return {left,y,min(376.f,W-18),h};
            }
            case Panel::Tracks:return popover(524);
            case Panel::Quick:case Panel::Queue:return popover(946);
            case Panel::Prefs:return center(1046,864);
            case Panel::Browse:case Panel::Match:case Panel::Help:return center(1046,800);
            case Panel::Network:return center(1046,632);
            case Panel::Playlist:return center(1046,590);
            case Panel::Onboard:return center(1090,760);
            case Panel::Disc:case Panel::Capture:return center(735,446);
            case Panel::Convert:return center(820,525);
            case Panel::Info:return center(780,570);
            case Panel::About:return center(650,472);
            case Panel::Confirm:return center(484,226);
            case Panel::Jump:return center(470,232);
            case Panel::Profiles:return center(570,450);
            default:return {};
        }
    }
    void drawPopup(){
        auto& g=graphics();Box b=ui.rect;
        if(!b.valid())return;
        hit(A::Background,b,{},false);
        if(ui.panel==Panel::Menu)paintMenu(b);
        else if(ui.panel==Panel::Queue||ui.panel==Panel::Quick||ui.panel==Panel::Tracks){
            g.shadow(b,10);g.fill(b,0x0e0e0e,10);
            g.fill({b.x,b.y,b.w,50},0x090909,10);g.fill({b.x,b.y+27,b.w,23},0x090909);
            if(ui.panel==Panel::Queue)paintQueue(b);
            else if(ui.panel==Panel::Tracks)paintTracks(b);
            else paintQuick(b);
            g.stroke(b,0x282828,10,.5f);
        }else if(ui.panel==Panel::Prefs)paintPreferences(b);
        else if(ui.panel==Panel::Browse)paintBrowse(b);
        else paintDialog(b);
    }
    void drawFront() {
        if(choice.shown())paintChoice();
        if(keyboard&&focus){
            Box b=findBox(focus);
            if(b.valid())graphics().stroke(b.pad(-2),accent,5,.9f,1.5f);
        }
        drawTip();drawMessage();
    }
    void render() {
        if(!output||!graphics().width||rendering)return;
        auto& g=graphics();
        rendering=true;
        struct Guard { bool& flag;~Guard(){flag=false;} } guard{rendering};
        syncPalette();
        W=g.area().w;H=g.area().h;dpi=g.dpi;
        clipBox=screen();clips.clear();hits.clear();animating=false;
        for(auto& s:scrolls)s.visible=false;
        if(auto f=engine.frames->consume())g.upload(f->width,f->height,f->pitch,f->bytes);
        barValue=smooth(barsMotion.at(now));
        if(barsMotion.running(now))animating=true;
        if(ui.closing&&!ui.motion.running(now)){ui={};choice.clear();}
        bool hasPopup=ui.panel!=Panel::None;
        bool sideAnimated=!hasPopup&&sideMotion.running(now)&&!mini;
        bool showSide=sideOpen&&!sideAnimated;
        bool choiceAnimated=choice.shown()&&choice.motion.running(now)&&!sideAnimated&&(!hasPopup||!ui.motion.running(now));
        bool overlay=hasPopup||sideAnimated||choiceAnimated;
        float t=hasPopup?ui.motion.at(now):sideMotion.at(now);
        bool reveal=(hasPopup||sideAnimated)&&t<1&&motion();
        if(reveal)animating=true;
        // Most playback frames need no intermediate textures. The library
        // keeps a copy of its last page for transitions between sections.
        const bool direct=!overlay&&!showSide;
        const bool flatPopup=hasPopup&&!reveal&&!choiceAnimated&&!tabMotion.running(now)&&!testMotion.running(now);
        if(!direct)g.ensureLayers();
        g.begin(direct?g.direct:flatPopup?g.over:g.base);
        disableHits=isModal(ui.panel);
        paintMain(showSide);
        disableHits=false;
        if(isModal(ui.panel))g.raw(screen(),0,0,(ui.panel==Panel::Onboard?.75f:.40f)*smooth(t));
        if(!overlay)drawFront();
        if(!flatPopup)g.end();
        std::optional<glass::Morph> lens;
        if(overlay){
            if(!flatPopup)g.overlay();
            if(hasPopup){
                ui.rect=panelBounds(ui.panel);
                drawPopup();
            }else if(sideAnimated){
                if(expanded){hits.clear();paintMain(true);}else drawLibrary();
            }
            if(choiceAnimated){
                g.end();g.ctx->CopyResource(g.base.texture.Get(),g.over.texture.Get());g.overlay();
            }
            drawFront();g.end();
            if(reveal&&glassEnabled()){
                Box from=hasPopup?ui.anchor:Box{89,6,28,28};
                Box to=hasPopup?ui.rect:sideBox;
                if(!from.valid())from=screen().center(32,32);
                if(to.valid())lens=glass::lens(from,to,hasPopup?10.f:1.f,t,dpi,g.viewport(),accent,prefs[P::glassPower]*.01f);
            }
        }
        if(!overlay&&showSide&&libraryMotion.running(now)&&g.retainedPage&&!mini&&motion()){
            // The library is normally part of the base image. Keep the movie
            // live outside the changing region while the layout switches.
            g.ctx->CopyResource(g.over.texture.Get(),g.base.texture.Get());
            g.restorePage(libraryTarget);t=libraryMotion.at(now);
            if(glassEnabled())lens=glass::lens(libraryOrigin,libraryTarget,3,t,dpi,g.viewport(),accent,prefs[P::glassPower]*.01f);
            overlay=animating=true;
        }else if(choiceAnimated){
            t=choice.motion.at(now);animating=true;
            if(glassEnabled())lens=glass::lens(choice.anchor,choice.bounds,9,t,dpi,g.viewport(),accent,prefs[P::glassPower]*.01f);
        }else if(hasPopup&&!reveal&&tabMotion.running(now)&&lastSection.valid()&&g.retainedPage&&!ui.closing){
            g.ctx->CopyResource(g.base.texture.Get(),g.over.texture.Get());
            g.restorePage(lastSection);
            t=tabMotion.at(now);animating=true;
            if(glassEnabled())lens=glass::lens(tabFrom,lastSection,3,t,dpi,g.viewport(),accent,prefs[P::glassPower]*.01f);
        }else if(hasPopup&&ui.panel==Panel::Prefs&&testMotion.running(now)&&!reveal&&tabDest.valid()){
            g.ctx->CopyResource(g.base.texture.Get(),g.over.texture.Get());
            g.overlay();demoPanel(tabDest);g.end();
            t=testMotion.at(now);
            if(glassEnabled())lens=glass::lens(testFrom,tabDest,9,t,dpi,g.viewport(),accent,prefs[P::glassPower]*.01f);
            animating=true;
        }
        if(!direct)g.compose(overlay,lens?&*lens:nullptr,overlay?smooth(t):1.f);
        g.present();lastRender=now;++redraws;
    }
