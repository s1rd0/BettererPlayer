    enum class RowType {Heading,Switch,Slider,Choice,Colors,Action,Delay,Eq,Note,Theme,Preview};
    struct PrefRow {
        RowType type;wstring name;P key=P::count;Key action{};wstring unit{};int step=1;
    };
    static wstring pageTitle(Page p) {
        const wchar_t* names[]={tr(L"General"),tr(L"Interface"),L"ShockGlass",tr(L"Privacy"),tr(L"Controls"),tr(L"Playback"),
            tr(L"Video"),tr(L"Audio"),tr(L"Subtitles"),tr(L"Library"),tr(L"Network"),tr(L"Performance"),tr(L"Tools"),tr(L"About")};
        return names[clamp(int(p),0,int(Page::About))];
    }
    static wstring profileLabel(int i){
        const wchar_t* names[]={tr(L"Movies"),tr(L"TV shows"),tr(L"Music"),tr(L"Work")};
        return names[clamp(i,0,3)];
    }
    static vector<wstring> optionNames(P p){
        switch(p) {
            case P::motion:return {tr(L"No animation"),tr(L"Fade"),L"ShockGlass"};
            case P::language:return {tr(L"Follow Windows"),L"English",L"Polski"};
            case P::theme:return {tr(L"Dark"),tr(L"Light"),tr(L"System")};
            case P::profile:return {tr(L"Movies"),tr(L"TV shows"),tr(L"Music"),tr(L"Work")};
            case P::fit:return {tr(L"Original aspect ratio"),tr(L"Fill and crop"),L"16:9",L"4:3",tr(L"Stretch")};
            case P::rotate:return {L"0°",L"90°",L"180°",L"270°"};
            case P::flip:return {tr(L"None"),tr(L"Horizontal"),tr(L"Vertical")};
            case P::repeat:return {tr(L"Disabled"),tr(L"Entire queue"),tr(L"Current file")};
            case P::wheel:return {tr(L"Disabled"),tr(L"Volume"),tr(L"Seek")};
            case P::sideRight:return {tr(L"Left"),tr(L"Right")};
            case P::subLang:case P::audioLang:return {tr(L"Auto"),tr(L"Polish"),tr(L"English"),tr(L"German"),tr(L"French")};
            case P::subColor:return {tr(L"White"),tr(L"Yellow"),tr(L"Light blue"),tr(L"Green"),tr(L"Salmon")};
            case P::subSize:return {tr(L"Very small"),tr(L"Small"),tr(L"Normal"),tr(L"Large"),tr(L"Very large")};
            case P::subOutline:return {tr(L"None"),tr(L"Thin"),tr(L"Medium"),tr(L"Thick")};
            case P::subEncoding:return {tr(L"Automatic"),L"UTF-8",L"Windows-1250",L"ISO-8859-2"};
            case P::soundChannel:return {L"Stereo",tr(L"Reverse stereo"),tr(L"Left channel"),tr(L"Right channel"),L"Dolby Surround"};
            default:return {};
        }
    }
    static wstring optionLabel(P p,int n){
        auto v=optionNames(p);return n>=0&&n<int(v.size())?v[n]:to_wstring(n);
    }
    vector<PrefRow> settingsRows(Page p,bool brief=false) {
        vector<PrefRow> rows;
        using R=RowType;
        auto heading=[&](wstring s){rows.push_back({R::Heading,std::move(s)});};
        auto note=[&](wstring s){rows.push_back({R::Note,std::move(s)});};
        auto toggleRow=[&](P key,wstring s){rows.push_back({R::Switch,std::move(s),key});};
        auto select=[&](P key,wstring s){rows.push_back({R::Choice,std::move(s),key});};
        auto adjust=[&](P key,wstring s,wstring unit=L"%",int step=1){rows.push_back({R::Slider,std::move(s),key,{},std::move(unit),step});};
        auto action=[&](Key key,wstring s){rows.push_back({R::Action,std::move(s),P::count,key});};
        switch(p) {
            case Page::General:
                heading(tr(L"Appearance"));
                rows.push_back({R::Theme,tr(L"Theme"),P::theme});
                rows.push_back({R::Colors,tr(L"Accent color"),P::accent});
                select(P::language,tr(L"Interface language"));
                select(P::profile,tr(L"Playback profile"));
                heading(tr(L"Startup"));
                toggleRow(P::rememberSize,tr(L"Remember window size and state"));
                toggleRow(P::autoplay,tr(L"Play files when opened"));
                toggleRow(P::fullStart,tr(L"Start in full screen"));
                heading(tr(L"Player"));
                action({A::Preferences,int(Page::Glass)},tr(L"Customize ShockGlass"));
                action(A::Hotkeys,tr(L"Keyboard shortcuts"));
                action({A::Show,int(Panel::Onboard)},tr(L"Show welcome screen"));
                action(A::ResetSettings,tr(L"Reset to defaults"));
                break;
            case Page::Interface:
                heading(tr(L"Window"));
                toggleRow(P::alwaysTop,tr(L"Always on top"));
                toggleRow(P::pauseMin,tr(L"Pause when minimized"));
                toggleRow(P::showExt,tr(L"Show file extension in title"));
                select(P::sideRight,tr(L"Library position"));
                adjust(P::uiScale,tr(L"Interface scale"),L"%",5);
                heading(tr(L"Playback controls"));
                toggleRow(P::idleBars,tr(L"Auto-hide controls in windowed mode"));
                adjust(P::hideTime,tr(L"Hide after"),L" s");
                toggleRow(P::osd,tr(L"On-screen messages"));
                toggleRow(P::hints,tr(L"Tooltips"));
                toggleRow(P::contrast,tr(L"Higher contrast"));
                action(A::MiniMode,tr(L"Toggle mini player"));
                break;
            case Page::Glass:
                heading(tr(L"Animations"));
                select(P::motion,tr(L"Window and panel transitions"));
                adjust(P::glassPower,tr(L"Refraction strength"),L"%",5);
                adjust(P::motionTime,tr(L"Transition duration"),L"%",5);
                toggleRow(P::sheen,tr(L"Highlight sliders and switches"));
                rows.push_back({R::Colors,tr(L"Accent color"),P::accent});
                note(systemAllowsMotion?tr(L"At 100%, panels open in 400 ms and views switch in 418 ms."):tr(L"Animations are disabled in Windows settings."));
                heading(tr(L"Preview"));
                rows.push_back({R::Preview,tr(L"Try ShockGlass")});
                action(A::ResetAppearance,tr(L"Restore default appearance"));
                break;
            case Page::Privacy:
                heading(tr(L"Data on this computer"));
                toggleRow(P::recent,tr(L"Remember recently opened files"));
                adjust(P::historySize,tr(L"History size"),L"",5);
                toggleRow(P::resume,tr(L"Remember playback positions"));
                toggleRow(P::restoreQueue,tr(L"Restore the local file queue"));
                note(tr(L"Stream addresses are excluded from history and autosave."));
                action(A::ClearHistory,tr(L"Clear history and playback positions"));
                break;
            case Page::Controls:
                heading(tr(L"Mouse and keyboard"));
                toggleRow(P::clickPause,tr(L"Click video to play or pause"));
                toggleRow(P::dblFull,tr(L"Double-click for full screen"));
                select(P::wheel,tr(L"Mouse wheel"));
                toggleRow(P::wheelInvert,tr(L"Reverse mouse wheel"));
                adjust(P::skip,tr(L"Seek step"),L" s");
                adjust(P::volumeStep,tr(L"Volume step"));
                toggleRow(P::shortcuts,tr(L"Enable keyboard shortcuts"));
                action(A::Hotkeys,tr(L"Edit keyboard shortcuts"));
                break;
            case Page::Playback:
                heading(tr(L"Playback"));
                adjust(P::speed,tr(L"Speed"),L"×",5);
                toggleRow(P::autoplay,tr(L"Play on open"));
                toggleRow(P::stopLast,tr(L"Stop after each file"));
                select(P::repeat,tr(L"Repeat"));
                toggleRow(P::shuffle,tr(L"Shuffle playback"));
                adjust(P::skip,tr(L"Skip interval"),L" s");
                heading(tr(L"A-B loop"));
                action(A::IntervalA,aTime>=0?tr(L"Start A   ")+timestamp(aTime):tr(L"Set start A"));
                action(A::IntervalB,bTime>0?tr(L"End B   ")+timestamp(bTime):tr(L"Set end B"));
                action(A::IntervalClear,tr(L"Clear A-B loop"));
                heading(tr(L"Time"));
                action(A::ChooseSleep,sleepUntil>0?tr(L"Stop in ")+to_wstring(int(std::ceil((sleepUntil-now)/60000)))+L" min":tr(L"Sleep timer"));
                action({A::Show,int(Panel::Jump)},tr(L"Jump to time…"));
                if(!brief)action(A::Info,tr(L"Media information"));
                break;
            case Page::Video:
                heading(tr(L"Video"));
                select(P::flip,tr(L"Flip"));
                select(P::rotate,tr(L"Rotation"));
                adjust(P::zoom,tr(L"Zoom"),L"%",5);
                select(P::fit,tr(L"Aspect ratio"));
                toggleRow(P::deinterlace,tr(L"Deinterlace"));
                heading(tr(L"Video filters"));
                adjust(P::bright,tr(L"Brightness"));adjust(P::contrastVideo,tr(L"Contrast"));adjust(P::saturation,tr(L"Saturation"));adjust(P::gamma,L"Gamma");
                action(A::ResetVideo,tr(L"Reset video"));
                action(A::Snapshot,tr(L"Save snapshot as PNG…"));break;
            case Page::Sound:
                heading(tr(L"Audio"));
                select(P::audioLang,tr(L"Audio language"));
                select(P::soundChannel,tr(L"Stereo mode"));
                toggleRow(P::boost,tr(L"Allow volume up to 200%"));
                toggleRow(P::rememberVolume,tr(L"Remember volume"));
                adjust(P::startVolume,tr(L"Startup volume"));
                heading(tr(L"Synchronization"));
                rows.push_back({R::Delay,tr(L"Audio delay"),P::audioDelay});
                adjust(P::audioDelay,tr(L"Offset"),L" ms",50);
                heading(tr(L"Equalizer"));
                toggleRow(P::eqOn,tr(L"Graphic equalizer"));
                rows.push_back({R::Eq,tr(L"Graphic equalizer")});
                action(A::ResetAudio,tr(L"Reset audio settings"));
                break;
            case Page::Subs:
                heading(tr(L"Subtitles"));
                toggleRow(P::subEnabled,tr(L"Show subtitles"));
                toggleRow(P::subAuto,tr(L"Detect nearby subtitle files"));
                select(P::subLang,tr(L"Subtitle language"));
                select(P::subEncoding,tr(L"Encoding"));
                action(A::AddSub,tr(L"Add subtitle file…"));
                action(A::StartMatch,tr(L"Match to queue…"));
                heading(tr(L"Synchronization"));
                rows.push_back({R::Delay,tr(L"Subtitle delay"),P::subDelay});
                adjust(P::subDelay,tr(L"Offset"),L" ms",50);
                heading(tr(L"Text appearance"));
                select(P::subSize,tr(L"Size"));select(P::subColor,tr(L"Color"));select(P::subOutline,tr(L"Outline"));
                adjust(P::subOpacity,tr(L"Text opacity"));adjust(P::subBack,tr(L"Background opacity"));
                toggleRow(P::subBold,tr(L"Bold"));
                adjust(P::subPosition,tr(L"Bottom margin"),L" px",5);
                note(tr(L"Style and language apply when you open a file."));
                action(A::Reload,tr(L"Apply to current file"));
                action(A::ResetSubs,tr(L"Reset subtitle style"));
                break;
            case Page::Library:
                heading(tr(L"Folders"));
                action({A::SetRoot,0},tr(L"Videos    ")+homeDir.wstring());
                action({A::SetRoot,1},tr(L"Music    ")+(prefs.directories.size()>1?prefs.directories[1]:knownMusic.wstring()));
                toggleRow(P::subFolders,tr(L"Include subfolders"));
                toggleRow(P::thumbnails,tr(L"Library thumbnails"));
                toggleRow(P::timelinePreview,tr(L"Timeline preview"));
                heading(tr(L"Queue"));
                toggleRow(P::queueNumbers,tr(L"Number queue items"));
                action(A::LoadPlaylist,tr(L"Load playlist…"));action(A::SavePlaylist,tr(L"Save playlist…"));
                action(A::ClearLibrary,tr(L"Clear favorites"));
                break;
            case Page::Network:
                heading(tr(L"Network streams"));
                toggleRow(P::allowNetwork,tr(L"Allow stream addresses"));
                adjust(P::networkCache,tr(L"Network buffer"),L" ms",100);
                note(tr(L"The new buffer size applies the next time you open a file."));
                action({A::Show,int(Panel::Network)},tr(L"Open stream…"));break;
            case Page::Performance:
                heading(tr(L"Decoding and buffering"));
                toggleRow(P::hwDecode,tr(L"Use hardware decoding with subtitles off"));
                note(tr(L"With subtitles on, the CPU decodes video and the GPU draws the interface."));
                toggleRow(P::dropLate,tr(L"Skip late frames"));
                adjust(P::fileCache,tr(L"Local file buffer"),L" ms",50);
                note(tr(L"Decoder settings apply when you open a file."));
                action(A::Reload,tr(L"Reopen current media"));
                heading(tr(L"Diagnostics"));
                note(graphics().software?tr(L"The interface uses the WARP software renderer."):tr(L"The interface and ShockGlass use Direct3D 11."));
                action(A::Info,tr(L"Show media information and statistics"));
                break;
            case Page::Tools:
                heading(tr(L"Tools"));
                action({A::Show,int(Panel::Convert)},tr(L"Convert file…"));
                action({A::Show,int(Panel::Capture)},tr(L"Preview capture device…"));
                action(A::Snapshot,tr(L"Save snapshot as PNG…"));
                action(A::Info,tr(L"Media information"));
                action(A::MiniMode,tr(L"Mini player"));
                break;
            case Page::About:
                heading(L"Betterer Player 1.1.0");
                note(tr(L"Engine  ·  libVLC ")+engine.api.version());
                note(tr(L"Design  ·  VLC Redesign, Juxtopposed"));
                note(tr(L"Animations  ·  ShockGlass, Direct3D 11"));
                action(A::About,tr(L"About and licenses"));
                break;
        }
        return rows;
    }
    static wstring formatSetting(P p,int value,const wstring &unit) {
        if(p==P::hideTime)return number(value/10.,1)+unit;
        if(p==P::speed)return number(value/100.,2)+unit;
        if(p==P::subDelay||p==P::audioDelay)return signedNumber(value)+unit;
        return to_wstring(value)+unit;
    }
    void colors(Box b,bool round=false){
        auto& g=graphics();float width=b.w/accents.size();
        for(int i=0;i<int(accents.size());i++) {
            Box r{b.x+i*width,b.y,width,b.h};Key key{A::Accent,i};
            hit(key,r);bool on=prefs[P::accent]==i;
            float size=round?min(42.f,width*.63f):min(20.f,width-8);
            float outer=round?size+17:width-2;
            if(on||hot==key)g.stroke(r.center(outer,round?outer:34),accents[i],round?outer*.5f:5,on?.83f:.4f,round?2.f:1.f);
            if(!round)g.raw(r.center(width-5,30),on?blend(0x151515,accents[i],.24f):0x090909,4);
            g.raw(r.center(size,size),accents[i],round?size/2:1,round&&!on?.7f:1);
        }
    }
    void segmented(Box b,P p) {
        auto& g=graphics();auto values=optionNames(p);float w=b.w/max(1.f,float(values.size()));
        g.fill(b,0x080808,6);
        for(int i=0;i<int(values.size());++i){
            Box cell{b.x+i*w+2,b.y+2,w-3,b.h-4};Key k{A::Setting,int(p),i};hit(k,cell);
            bool on=prefs[p]==i;
            g.fill(cell,on?blend(0x0d0d0d,accent,.24f):blend(0x1b1b1b,0x292929,hover(k)),4);
            float fontSize=cell.w<80?11.f:13.f;
            g.text(values[i],cell.pad(2,0),fontSize,on?accent:0xbdbdbd,Center);
        }
    }
    void equalizer(Box b,bool small){
        auto& g=graphics();
        combo(A::ChoosePreset,{b.x,b.y+3,b.w,34},eqPreset>=0&&eqPreset<int(engine.presets.size())?engine.presets[eqPreset]:tr(L"Custom settings"));
        float w=b.w/11;
        for(int i=0;i<11;++i){
            int db=i==0?prefs[P::eqGain]:prefs.eq[i-1];
            float midX=b.x+(i+.5f)*w;
            Box hitBox{midX-w*.46f,b.y+51,w*.92f,b.h-112};
            Box rail=hitBox.center(min(14.f,w*.42f),hitBox.h);
            Key key{A::EqBand,i};hit(key,hitBox,number(db/10.,1)+L" dB");
            g.fill(rail,0x080808,5);g.stroke(rail,0x222222,5);
            float y=rail.cy()-db*.005f*(rail.h*.5f-5);
            g.fill({rail.x+3,min(y,rail.cy()),rail.w-6,std::abs(rail.cy()-y)},accent,2,.29f);
            g.fill({midX-min(12.f,w*.37f),y-4,min(24.f,w*.74f),8},prefs[P::eqOn]?accent:0x656565,4);
            auto freq=i==0?0:engine.frequencies[i-1];
            auto label=i==0?L"Pre":freq>=1000?number(freq/1000.,std::fmod(freq,1000.f)>0?1:0)+L"k":to_wstring(int(freq));
            g.text(label,{midX-w/2,rail.b()+6,w,20},small?10.f:12.f,0xa0a0a0,Center);
            g.text(number(db/10.,small?0:1),{midX-w/2,rail.b()+27,w,20},small?10.f:12.f,0xcacaca,Center);
        }
    }
    float prefHeight(RowType type,bool small)const{
        switch(type){
            case RowType::Heading:return 47;
            case RowType::Note:return 36;
            case RowType::Eq:return small?235.f:283.f;
            case RowType::Slider:return small?70.f:46.f;
            case RowType::Preview:return 163;
            case RowType::Choice:return small?52.f:46.f;
            case RowType::Action:return 48;
            default:return 46;
        }
    }
    void settingsBody(Box b,const vector<PrefRow>& rows,bool small) {
        auto& g=graphics();float pad=small?20.f:26.f;
        float height=18;for(auto& row:rows)height+=prefHeight(row.type,small);
        float y=beginScroll(Scroll::Content,b,height)+4;
        for(auto& row:rows) {
            float h=prefHeight(row.type,small);
            Box r{b.x+pad,y,b.w-2*pad,h};y+=h;if(!r.intersect(b).valid())continue;
            P key=row.key;
            int value=key==P::count?0:prefs[key];float right=small?r.w*.58f:min(318.f,r.w*.51f);
            Box control{r.r()-right,r.cy()-17,right,34};
            Box name{r.x,r.y,r.w-right-13,r.h};
            if(row.type==RowType::Switch)name.w=r.w-85;
            switch(row.type){
                case RowType::Heading:
                    g.text(row.name,r.move(0,4),16,0xe3e3e3,Left,500);
                    break;
                case RowType::Note:
                    g.text(row.name,r,small?11.f:13.f,0x8e8e8e);hit(A::Background,r,row.name,false);break;
                case RowType::Switch:
                    g.text(row.name,name,14,0xbcbcbc);toggle({r.r()-65,r.y,65,r.h},key,row.name);break;
                case RowType::Slider:{
                    auto label=formatSetting(key,value,row.unit);auto range=Settings::range(key);
                    if(small){
                        g.text(row.name,{r.x,r.y,r.w-90,31},14,0xbbbbbb);
                        g.text(label,{r.r()-88,r.y,88,31},13,0xc6c6c6,Right);
                        control={r.x,r.y+29,r.w,30};
                    }else{
                        g.text(row.name,name,14,0xbcbcbc);
                        g.text(label,{r.r()-84,r.y,84,r.h},13,0xc6c6c6,Right);
                        control.w-=88;
                    }
                    slider({A::Setting,int(key),-100000-row.step},control,float(value-range.lo)/float(range.hi-range.lo),row.name,range.lo<0);
                    break;
                }
                case RowType::Choice:
                    g.text(row.name,name,14,0xbcbcbc);
                    combo({A::Select,int(key)},control,optionLabel(key,value),true,row.name);break;
                case RowType::Theme:g.text(row.name,name,14,0xbcbcbc);segmented(control,key);break;
                case RowType::Colors:g.text(row.name,name,14,0xbcbcbc);colors(control);break;
                case RowType::Action:{
                    bool enable=!(row.action.a==A::Snapshot&&!g.frame)&&!(row.action.a==A::Reload&&!active())
                        &&!(row.action.a==A::SavePlaylist&&queue.items.empty());
                    button(row.action,r.pad(0,6),row.name,false,enable,0,row.name);break;
                }
                case RowType::Delay:syncLine(r,key);break;
                case RowType::Eq:equalizer(r,small);break;
                case RowType::Preview:{
                    g.fill(r.pad(0,4),0x171717,8);
                    Box buttonBox{r.x+16,r.cy()-18,min(174.f,r.w*.46f),36};
                    button(A::TestGlass,buttonBox,tr(L"Try effect"),true);
                    testFrom=buttonBox;
                    auto b2=Box{buttonBox.r()+12,r.y+16,r.r()-buttonBox.r()-26,r.h-32};
                    tabDest=b2;
                    if(!testMotion.running(now)){
                        demoPanel(b2);
                    }else{
                        for(float x=b2.x+7;x<b2.r()-10;x+=12)g.fill({x,b2.cy()-28,1,56},0x383838);
                        animating=true;
                    }
                    break;
                }
            }
        }
        endScroll(Scroll::Content);
    }
    void demoPanel(Box b){
        auto& g=graphics();g.shadow(b,9,.5f);g.fill(b,0x0b0b0b,9);g.stroke(b,0x303030,9);
        g.glyph(0xe7f0,{b.x+12,b.y+10,32,28},17,accent);
        g.text(tr(L"Subtitles"),{b.x+47,b.y+10,b.w-57,28},14,0xd1d1d1);
        g.checkmark({b.x+12,b.y+49,32,31},accent);
        g.text(tr(L"Polish"),{b.x+47,b.y+49,b.w-57,31},14,0xcacaca);
        g.text(tr(L"English"),{b.x+47,b.y+82,b.w-57,30},14,0x8a8a8a);
    }
    void paintPreferences(Box b) {
        auto& g=graphics();g.shadow(b,12);
        g.fill(b,0x0e0e0e,12);g.fill({b.x,b.y,b.w,50},0x090909,12);
        g.fill({b.x,b.y+28,b.w,22},0x090909);
        float navW=min(201.f,max(155.f,b.w*.235f));
        Box pane{b.x+7,b.y+57,navW,b.h-64};
        g.fill(pane,0x191919,6);
        Box search{b.x+7,b.y+8,navW,34};
        editor(Field::PrefSearch,search,tr(L"Search"),0xe721);
        wstring query=lower(trim(input(Field::PrefSearch).text));
        Box header{pane.r()+32,b.y,b.r()-pane.r()-95,50};
        g.text(query.empty()?tr(L"Preferences   /   ")+pageTitle(page):tr(L"Search results"),header,16,0xcfcfcf);
        glyphButton(A::ClosePanel,{b.r()-47,b.y+7,36,36},0xe711,tr(L"Close   ·   Esc"),15);
        std::array<wchar_t,14> symbols={0xe9e9,0xe7c9,0xe91b,0xea18,0xe765,0xe768,0xe8b2,0xe767,0xe7f0,0xe8b7,0xe968,0xe9d9,0xe90f,0xe946};
        float y=beginScroll(Scroll::Left,pane.pad(3,5),14*46+3*39+12);
        vector<PrefRow> results;
        for(int i=0;i<=int(Page::About);++i){
            if(i==0||i==5||i==10){
                const wchar_t* name=i==0?tr(L"Application"):i==5?tr(L"Media"):L"System";
                g.text(name,{pane.x+17,y,pane.w-32,39},13,0x898989);y+=39;
            }
            Box item{pane.x+5,y+2,pane.w-10,41};y+=46;
            auto id=Page(i);bool on=query.empty()&&id==page;
            auto title=pageTitle(id);
            if(!query.empty()) {
                auto set=settingsRows(id);
                bool entire=lower(title).find(query)!=wstring::npos;
                bool first=true;
                for(auto& row:set)if(row.type!=RowType::Heading&&row.type!=RowType::Note&&(entire||lower(row.name).find(query)!=wstring::npos)){
                    if(first){first=false;results.push_back({RowType::Heading,title});}
                    results.push_back(row);
                }
            }
            if(!item.intersect(pane).valid())continue;
            if(on)g.fill(item,0x242424,4);
            float k=react({A::SettingsPage,i},item);
            g.glyph(symbols[i],{item.x+5,item.y,33,item.h},17,on?accent:0x989898);
            g.text(title,{item.x+45,item.y,item.w-47,item.h},14,on?0xffffff:blend(0xa6a6a6,0xe1e1e1,k));
        }
        endScroll(Scroll::Left);
        Box area{pane.r()+6,b.y+51,b.r()-pane.r()-7,b.h-54};
        if(query.empty())settingsBody(area,settingsRows(page),area.w<540);
        else if(results.empty())g.text(tr(L"No matching settings"),area,15,0x949494,Center);
        else settingsBody(area,results,area.w<540);
        g.stroke(b,0x292929,12,.55f);
    }
    void paintQuick(Box b){
        tabs({b.x+6,b.y,b.w-12,50},{tr(L"Playback"),tr(L"Video"),tr(L"Audio"),tr(L"Subtitles")},ui.tab,{0,0xe8b2,0xe767,0xe7f0});
        auto p=Page(int(Page::Playback)+ui.tab);
        settingsBody({b.x,b.y+51,b.w,b.h-167},settingsRows(p,true),true);
        separator({b.x+1,b.b()-111,b.w-2,1});
        combo(A::Profile,{b.x+20,b.b()-96,b.w-40,37},tr(L"Profile   ·   ")+profileLabel(prefs[P::profile]));
        button({A::Preferences,int(p)},{b.x+20,b.b()-48,b.w-40,32},tr(L"Open all preferences"),false,true,0xe713);
    }
    void resetRange(std::initializer_list<P> list){
        for(P key:list)prefs.set(key,Settings::range(key).def);dirty();
    }
    void applyProfile(int idx){
        prefs.set(P::profile,idx);
        prefs.set(P::speed,100);
        prefs.set(P::fit,0);
        prefs.set(P::repeat,idx==2?1:0);
        prefs.set(P::stopLast,idx==0||idx==3);
        prefs.set(P::skip,idx==2?5:idx==3?3:10);
        prefs.set(P::alwaysTop,idx==3);
        prefs.set(P::idleBars,idx==0);
        prefs.set(P::pauseMin,idx!=2);
        prefs.set(P::eqOn,0);
        if(idx==2&&engine.presets.size()>1){eqPreset=1;engine.preset(eqPreset,prefs);}
        engine.eq(prefs);engine.rate(prefs[P::speed]);pinWindow();
        notify(tr(L"Profile   ·   ")+profileLabel(idx));dirty();
    }
    void changeSetting(P p,int value,bool commit=true) {
        if(p==P::count)return;
        auto prev=prefs[p];prefs.set(p,value);int v=prefs[p];
        auto range=Settings::range(p);
        if(range.lo==0&&range.hi==1&&prev!=v){
            auto& m=toggles[(size_t)p];if(!m.running(now))m.direct(float(prev));m.toward(float(v),now,ms(190));
        }
        switch(p) {
            case P::language:applyLanguage();break;
            case P::profile:applyProfile(v);break;
            case P::volume:changeVolume(v);break;
            case P::boost:if(!v&&prefs[P::volume]>100)changeVolume(100);break;
            case P::mute:engine.volume(prefs);notify(v?tr(L"Muted"):tr(L"Sound on"),false,1100);break;
            case P::speed:
                if(!engine.rate(v)&&active()){prefs.set(p,prev);notify(tr(L"Could not change speed."),true);}
                break;
            case P::subDelay:case P::audioDelay:engine.delays(prefs);break;
            case P::soundChannel:engine.channel(v);break;
            case P::eqOn:case P::eqGain:engine.eq(prefs);break;
            case P::bright:case P::contrastVideo:case P::saturation:case P::gamma:engine.adjust(prefs);break;
            case P::deinterlace:engine.deinterlace(v!=0);break;
            case P::alwaysTop:pinWindow();break;
            case P::uiScale:if(commit)resizeWindow();break;
            case P::subEnabled:
                if(active()){
                    refreshTracks();
                    if(v){for(auto& tr:tracks[0])if(tr.id>=0){chooseTrack(TrackKind::Sub,tr.id,false);break;}}
                    else chooseTrack(TrackKind::Sub,-1,false);
                }
                break;
            case P::subFolders:if(sideOpen)refreshSide();break;
            case P::subAuto:case P::subLang:case P::audioLang:case P::hwDecode:case P::dropLate:
            case P::subSize:case P::subColor:case P::subEncoding:case P::subOutline:case P::subBold:
            case P::subOpacity:case P::subBack:case P::subPosition:
                if(active()&&commit)notify(tr(L"This setting will apply when you open a file."));break;
            case P::shuffle:queue.bag.clear();queue.previous.clear();break;
            case P::motion:
                if(!motion()){ui.motion.direct(1);tabMotion.direct(1);testMotion.direct(1);sideMotion.direct(sideOpen?1.f:0.f);}
                break;
            case P::recent:case P::resume:case P::restoreQueue:
                prefs.normalize();if(nav==Nav::Recent&&sideOpen)refreshSide();break;
            case P::showExt:if(wnd&&!offscreen)SetWindowTextW(wnd,current()?(fileTitle()+L"  -  "+Title).c_str():Title);break;
            default:break;
        }
        syncPalette();dirty();
    }
