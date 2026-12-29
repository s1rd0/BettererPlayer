    static wstring navLabel(Nav n){
        switch(n){
            case Nav::Home:return tr(L"Home");
            case Nav::Videos:return tr(L"Videos");
            case Nav::Music:return tr(L"Music");
            case Nav::Streams:return tr(L"Network");
            case Nav::Lists:return tr(L"Saved playlists");
            case Nav::Recent:return tr(L"Recent");
            default:return tr(L"Add");
        }
    }
    void toggleSide(bool show) {
        if(mini)return;
        libraryMotion.direct(1);
        if(show&&ui.panel!=Panel::None)hidePanel(true);
        sideOpen=show;
        if(show)refreshSide();
        sideMotion.toward(show?1.f:0.f,now,ms(show?418:280));
        if(!show&&edit==Field::SideSearch)edit=Field::None;
        if(!show&&!sideMotion.running(now))expanded=false;
        lastActivity=now;invalidate();
    }
    void animateLibrary(Box origin,bool entire=false){
        if(!motion()||!sideOpen||!output||mini||ui.panel!=Panel::None||!origin.valid())return;
        libraryOrigin=origin;
        libraryTarget=entire?Box{0,40,W,H-40}:sideContent;
        if(!libraryTarget.valid())return;
        if(!libraryMotion.running(now))graphics().rememberPage(true);
        sideMotion.direct(1);
        libraryMotion.open(now,ms(entire?418:300));
    }
    void selectNav(Nav n,bool record=true) {
        if(n==Nav::Add){browse(Purpose::Enqueue,{});return;}
        if(record&&n!=nav){navHistory.resize(lastNavIndex+1);navHistory.push_back(n);lastNavIndex++;}
        if(nav!=n)animateLibrary(findBox({A::SideNav,int(n)}));
        nav=n;sideSearch=false;edit=Field::None;input(Field::SideSearch).assign(L"");
        scroll(Scroll::Side).pos=0;refreshSide();invalidate();
    }
    void filterSide() {
        auto search=lower(trim(input(Field::SideSearch).text));sideVisible.clear();
        for(int i=0;i<int(sideItems.size());i++)
            if(search.empty()||lower(displayName(sideItems[i])).find(search)!=wstring::npos)sideVisible.push_back(i);
        if(sideDesc)std::reverse(sideVisible.begin(),sideVisible.end());
    }
    void refreshSide(){
        if(!sideOpen&&nav==Nav::Home)return;
        if(busySide&&importAction!=0)return;
        sideItems.clear();busySide=false;
        switch(nav){
            case Nav::Home: {
                sideItems=prefs.favorites;
                sideItems.reserve(sideItems.size()+queue.items.size());
                std::unordered_set<wstring_view> favorites(prefs.favorites.begin(),prefs.favorites.end());
                for(auto& row:queue.items)if(!favorites.contains(row.path))sideItems.push_back(row.path);
                break;
            }
            case Nav::Videos:case Nav::Music: {
                fs::path dir=nav==Nav::Videos?homeDir:knownMusic;
                if(nav==Nav::Music&&prefs.directories.size()>1)dir=prefs.directories[1];
                loadDirectory(dir,0);break;
            }
            case Nav::Streams:sideItems=networkItems;break;
            case Nav::Lists: {
                auto p=prefs.dir/L"Playlists";std::error_code ec;
                savedLists.clear();
                if(fs::is_directory(p,ec)){
                    Listing job;job.dir=p;job.purpose=Purpose::Playlist;
                    for(auto& f:enumerate(std::move(job)).files)if(f.type==FileType::Playlist){savedLists.push_back(f.path);sideItems.push_back(f.path.wstring());}
                }
                break;
            }
            case Nav::Recent:sideItems=prefs.recent;break;
            default:break;
        }
        filterSide();
    }
    void loadDirectory(const fs::path &path,int use) {
        Listing q;q.dir=path;q.recursive=!!prefs[P::subFolders];q.mediaOnly=use!=3;
        if(use==3)q.purpose=Purpose::Subtitle;
        importDir=path;importAction=use;busySide=true;libraryReader.request(std::move(q));invalidate();
    }
    void readDirectory(Listing list) {
        int use=importAction;importAction=0;busySide=false;
        if(!list.error.empty()){notify(list.error,true);return;}
        if(list.limited)notify(tr(L"Loaded the first 20,000 files."),true);
        vector<wstring> paths;
        for(auto& f:list.files) {
            if(f.type==FileType::Directory)continue;
            if(use==0&&((nav==Nav::Videos&&f.type!=FileType::Video)||(nav==Nav::Music&&f.type!=FileType::Sound)))continue;
            paths.push_back(f.path.wstring());
        }
        if(use==0){
            if(nav!=Nav::Videos&&nav!=Nav::Music)return;
            sideItems=std::move(paths);currentSidePath=list.dir;filterSide();
        }else if(use==3){
            matches.clear();
            auto results=matchSubtitles(queue,paths);
            for(int i=0;i<queue.count();i++)
                if(results[i]>=0)matches.push_back({i,paths[results[i]],true});
            show(Panel::Match,{},0);
        }else enqueueFiles(paths,use==2,false);
        invalidate();
    }
    void sideThumbnail(const wstring &path,Box b,bool big,bool currentItem) {
        auto& g=graphics();
        auto type=isURL(path)?FileType::Video:fileType(path);
        auto t=preview(path,prefs[P::thumbnails]&&type==FileType::Video);
        g.fill(b,0x191919,big?8.f:4.f);
        if(t&&t->bmp){
            auto target=fitted(float(t->w),float(t->h),b);
            if(!big){target=b.center(b.h*float(t->w)/max(1u,t->h),b.h);push(b);}
            g.image(t->bmp.Get(),target);
            if(!big)pop();
        }else {
            g.glyph(type==FileType::Sound?0xe8d6:type==FileType::Playlist?0xe90b:isURL(path)?0xe774:0xe8b2,b,big?32.f:16.f,0x858585);
        }
        if(currentItem){
            float percent=duration>0?sat(float(double(position)/duration)):0;
            g.fill({b.x,b.b()-2,percent*b.w,2},accent);
            if(!big){g.raw(b,0x101010,4,.65f);g.glyph(0xe768,b,16,accent);}
        }
    }
    void sideRail(Box b){
        auto& g=graphics();g.fill(b,0x191919,expanded?7.f:0);
        const char* names[]={"home","library","video","stream","lists","recent","add"};
        float height=min(46.f,(b.h-10)/7);
        for(int i=0;i<7;i++){
            Box row{b.x+8,b.y+7+i*height,b.w-16,height-3};
            bool on=int(nav)==i;auto text=navLabel(Nav(i));
            float k=react({A::SideNav,i},row,text);
            Box icon{row.x,row.y,34,row.h};
            Color tint=on?accent:k>0?blend(0x929292,0xf5f5f5,k):0;
            if(i==2)g.glyph(0xe8d6,icon,18,tint?tint:0x9a9a9a);
            else g.icon(names[i],icon,1,1,tint);
            if(expanded)g.text(text,{row.x+42,row.y,row.w-44,row.h},14,on?0xe8e8e8:0xb4b4b4);
        }
    }
    void drawLibrary(){
        auto& g=graphics();
        float rail=expanded?min(200.f,max(130.f,W*.20f)):50.f;
        float w=expanded?W:min(427.f,W-25);
        float y=40;
        sideBox={prefs[P::sideRight]?W-w:0,y,w,H-y-(expanded?0:54)};
        if(expanded)g.fill(sideBox,0x0e0e0e);
        else {g.shadow(sideBox,0);g.fill(sideBox,0x0e0e0e);}
        hit(A::Background,sideBox,{},false);
        bool flip=prefs[P::sideRight]!=0;
        Box railBox{flip?sideBox.r()-rail:sideBox.x,y,rail,sideBox.h};if(expanded)railBox=railBox.pad(5,7);
        sideRail(railBox);
        Box b{flip?sideBox.x:sideBox.x+rail,y,w-rail,sideBox.h};
        sideContent=b;
        Box row{b.x+16,b.y+16,b.w-32,32};
        glyphButton(A::SideBack,{row.x,row.y,31,32},0xe72b,tr(L"Back"),15,false,lastNavIndex>0);
        glyphButton(A::SideNext,{row.x+34,row.y,31,32},0xe72a,tr(L"Next"),15,false,lastNavIndex+1<(int)navHistory.size());
        wstring heading=navLabel(nav);
        if(expanded&&(nav==Nav::Music||nav==Nav::Videos)&&!currentSidePath.empty())heading+=L"   ›   "+currentSidePath.filename().wstring();
        bool wide=expanded&&b.w>=750;
        g.text(heading,{row.x+73,row.y,row.w-(wide?620.f:158.f),row.h},16,0xcacaca);
        glyphButton(A::SideExpand,{row.r()-31,row.y,31,32},expanded?0xe73f:0xe8a7,expanded?tr(L"Collapse library"):tr(L"Expand library"),16);
        iconButton(A::SideAdd,{row.r()-69,row.y,32,32},"menu",tr(L"Library options"));
        if(!wide)row.y+=44;
        float end=row.r()-(wide?80:0);
        if(wide||sideSearch){
            float fw=wide?min(325.f,b.w*.24f):row.w-110;
            editor(Field::SideSearch,{end-fw,row.y,fw,33},tr(L"Search"),0xe721);
            end-=fw+7;
        }else{
            glyphButton(A::SideSearch,{end-32,row.y,32,32},0xe721,tr(L"Search"),16);end-=34;
        }
        glyphButton(A::SideView,{end-32,row.y,32,32},grid?0xe8fd:0xf0e2,grid?tr(L"List view"):tr(L"Grid view"),16);
        glyphButton(A::SideSort,{end-68,row.y,32,32},0xe8cb,tr(L"Reverse order"),16,sideDesc);
        if(!sideSearch||wide){
            auto count=to_wstring(sideVisible.size())+(sideVisible.size()==1?tr(L" item"):tr(L" items"));
            g.text(count,{wide?end-170:row.x+4,row.y,92,32},14,0x939393,wide?Right:Left);
        }
        separator({b.x+20,row.b()+12,b.w-40,1});
        Box list{b.x+9,row.b()+23,b.w-18,b.b()-row.b()-35};
        int columns=grid?max(1,int(list.w/300)):(wide?max(1,int(list.w/380)):1);sideCols=columns;
        float cell=(list.w-9)/columns;
        float cardH=grid?(cell-22)*.5625f+58:43;
        bool plus=nav==Nav::Lists||nav==Nav::Streams;
        float top=beginScroll(Scroll::Side,list,std::ceil(float(sideVisible.size())/columns)*cardH+(plus?47:0));
        if(plus){
            Key make=nav==Nav::Lists?Key{A::Show,int(Panel::Playlist)}:Key{A::Show,int(Panel::Network)};
            Box action{list.x+4,top,min(305.f,list.w-10),37};
            react(make,action);g.icon("add",{action.x+2,action.y,32,action.h});
            g.text(nav==Nav::Lists?tr(L"Create playlist"):tr(L"Open stream"),{action.x+40,action.y,action.w-44,action.h},14,0xbebebe);
            top+=47;
        }
        if(sideVisible.empty()&&!plus){
            wstring msg=busySide?tr(L"Loading…"):nav==Nav::Recent&&!prefs[P::recent]?tr(L"History is off"):input(Field::SideSearch).text.empty()?tr(L"No media"):tr(L"No results");
            g.text(msg,{list.x+7,top+18,list.w-14,32},14,0x9b9b9b,Center);
            if(!busySide&&input(Field::SideSearch).text.empty()){
                bool priv=nav==Nav::Recent&&!prefs[P::recent];
                bool folder=nav==Nav::Videos||nav==Nav::Music;
                button(priv?Key{A::Preferences,int(Page::Privacy)}:Key{A::Browse,int(folder?Purpose::Library:Purpose::Media)},
                   {list.cx()-94,top+66,188,34},priv?tr(L"History settings"):folder?tr(L"Choose folder"):tr(L"Open file"),true);
            }
        }
        int first=max(0,int((list.y-top)/cardH)*columns);
        for(int i=first;i<int(sideVisible.size());++i) {
            int idx=sideVisible[i];auto& path=sideItems[idx];bool activeRow=current()&&path==current()->path;
            Box card{list.x+cell*(i%columns)+5,top+(i/columns)*cardH,cell-8,cardH-3};
            if(card.y>=list.b())break;
            if(card.b()<=list.y)continue;
            float k=react({A::SideItem,idx},card,displayName(path),false,7);
            Box image=grid?Box{card.x+6,card.y+6,cell-22,(cell-22)*.5625f}:Box{card.x+6,card.y+4,32,32};
            sideThumbnail(path,image,grid,activeRow);
            Box t=grid?Box{image.x,image.b()+6,image.w,31}:Box{image.r()+10,card.y,card.w-64,card.h};
            auto name=displayName(path);
            if(nav==Nav::Lists)name=fs::path(name).stem().wstring();
            if(nav==Nav::Streams&&path.starts_with(L"http"))name=displayName(path);
            g.text(name,t,14,activeRow?accent:blend(0xaaaaaa,0xffffff,k));
        }
        endScroll(Scroll::Side);
        if(expanded&&current()&&active()){
            float mw=min({392.f,b.w*.46f,(b.h-160)*1.65f});float mh=mw*.5625f+104;
            if(mw<180)return;
            Box miniBox{b.r()-mw-14,b.b()-mh-14,mw,mh};
            g.shadow(miniBox,9);g.fill(miniBox,0x1c1c1c,9);g.stroke(miniBox,0x323232,9);
            hit(A::Background,miniBox,{},false);
            Box v{miniBox.x+9,miniBox.y+9,mw-18,(mw-18)*.5625f};
            movie(v,true);hit(A::MiniPlay,v,tr(L"Back to video"));
            if(v.has(mx,my))miniControls(v,false);
            Box timelineRail{v.x,v.b()+5,v.w,13};g.fill(timelineRail,0x090909,3);
            g.fill({timelineRail.x+2,timelineRail.y+2,(timelineRail.w-4)*sat(float(double(position)/max<i64>(1,duration))),9},accent,3,.7f);hit(A::MiniSeek,timelineRail);
            g.text(fileTitle(),{timelineRail.x+6,timelineRail.b()+6,timelineRail.w-46,29},14,0xc9c9c9);
            g.text(timestamp(displayTime)+L"   /   "+timestamp(duration),{timelineRail.x+6,timelineRail.b()+35,timelineRail.w-50,24},13,0x969696);
            iconButton(A::Queue,{miniBox.r()-47,miniBox.b()-44,36,32},"playlist",tr(L"Queue"));
        }
    }
