    static wstring browseName(Purpose p){
        switch(p){
            case Purpose::Media:return L"Otwórz plik multimedialny";
            case Purpose::Enqueue:return L"Dodaj do kolejki";
            case Purpose::Folder:return L"Otwórz folder";
            case Purpose::MediaRoot:case Purpose::Library:return L"Wybierz folder biblioteki";
            case Purpose::Subtitle:return L"Dodaj napisy";
            case Purpose::SubFolder:return L"Dopasuj napisy do kolejki";
            case Purpose::Audio:return L"Dodaj ścieżkę dźwiękową";
            case Purpose::Playlist:return L"Wczytaj listę odtwarzania";
            case Purpose::SavePlaylist:return L"Zapisz listę odtwarzania";
            case Purpose::SaveSnapshot:return L"Zapisz klatkę filmu";
            case Purpose::ConvertSource:return L"Wybierz plik wejściowy";
            case Purpose::ConvertDest:return L"Wybierz plik docelowy";
            default:return L"Pliki";
        }
    }
    void browse(Purpose purpose,Box anchor,fs::path initial={}){
        backPanel=ui.panel;backTab=ui.tab;backAnchor=ui.anchor;
        if(backPanel==Panel::Menu||backPanel==Panel::Browse)backPanel=Panel::None;
        if(initial.empty()){
            initial=!preferredFolder.empty()?preferredFolder:homeDir;
            if((purpose==Purpose::Subtitle||purpose==Purpose::Audio||purpose==Purpose::SubFolder||purpose==Purpose::Media)&&current()&&!isURL(current()->path))
                initial=fs::path(current()->path).parent_path();
            if(purpose==Purpose::SaveSnapshot)initial=known(FOLDERID_Pictures);
            if(purpose==Purpose::ConvertDest&&!convertInput.empty())initial=convertInput.parent_path();
        }
        std::error_code ec;
        if(!fs::is_directory(initial,ec))initial=known(FOLDERID_Profile);
        browser=Browser{};browser.purpose=purpose;browser.initPlaces();
        browser.places[0].second=homeDir;
        browser.places[1].second=prefs.directories.size()>1?fs::path(prefs.directories[1]):knownMusic;
        show(Panel::Browse,anchor);goFolder(initial);
        auto& name=input(Field::Name);
        if(purpose==Purpose::SavePlaylist)name.assign(L"Moja lista.m3u8",true);
        else if(purpose==Purpose::ConvertDest)name.assign(convertInput.stem().wstring()+L" - wynik"+exportExtension(),true);
        else if(purpose==Purpose::SaveSnapshot){
            auto label=timestamp(displayTime,true);std::replace(label.begin(),label.end(),L':',L'-');
            name.assign(L"Klatka "+label+L".png",true);
        }else name.assign(L"");
        if(saving(purpose))edit=Field::Name;
    }
    void goFolder(fs::path p,bool add=true){
        browser.navigate(std::move(p),folders,add);
        input(Field::Path).assign(browser.dir.wstring());input(Field::Filter).assign(L"");
        if(!saving(browser.purpose))input(Field::Name).assign(L"");
        edit=Field::None;focus={};scroll(Scroll::Content).pos=0;invalidate();
    }
    void goParent(){
        auto p=browser.dir.parent_path();if(p==browser.dir)p.clear();goFolder(p);
    }
    void explorePath(){
        auto text=unquote(input(Field::Path).text);
        if(text.empty()){goFolder({});return;}
        wchar_t expandedPath[32768]{};auto length=ExpandEnvironmentStringsW(text.c_str(),expandedPath,(DWORD)std::size(expandedPath));
        if(length&&length<std::size(expandedPath))text=expandedPath;
        fs::path p=text;
        if(p.is_relative())p=browser.dir/p;
        std::error_code ec;
        if(fs::is_regular_file(p,ec)&&!folderOnly(browser.purpose)){
            input(Field::Name).assign(p.wstring());browser.selected.clear();edit=Field::Name;acceptBrowser();return;
        }
        goFolder(p);
    }
    void browserBack(){
        auto p=backPanel;int tab=backTab;auto anchor=backAnchor;
        folders.cancel();
        if(p==Panel::None)hidePanel();
        else if(p==Panel::Onboard){show(p,anchor,tab);onboarding=0;}
        else if(p==Panel::Playlist){
            auto copy=playlistFiles;auto name=input(Field::PlaylistName).text;show(p,anchor,tab);
            playlistFiles=std::move(copy);input(Field::PlaylistName).assign(name);
        }else if(p==Panel::Convert){
            auto from=convertInput,to=convertOutput;show(p,anchor,tab);convertInput=from;convertOutput=to;
        }else show(p,anchor,tab);
    }
    void selectFile(int i,bool ctrl=false,bool shift=false,bool enter=false){
        if(i<0||i>=(int)browser.visible.size())return;
        auto& f=browser.files[browser.visible[i]];
        if(f.type==FileType::Directory&&enter){goFolder(f.path);return;}
        browser.choose(i,ctrl,shift);browser.overwrite.clear();
        if(f.type!=FileType::Directory&&browser.selected.size()==1)
            input(Field::Name).assign(browser.files[browser.visible[*browser.selected.begin()]].name);
        else if(!saving(browser.purpose))input(Field::Name).assign(L"");
        if(enter)acceptBrowser();
        invalidate();
    }
    void setLibraryRoot(const fs::path &p,int index){
        if(prefs.directories.empty())prefs.directories.push_back(homeDir.wstring());
        if(index==1&&prefs.directories.size()<2)prefs.directories.push_back(knownMusic.wstring());
        prefs.directories[index]=p.wstring();if(!index)homeDir=p;
        if(sideOpen)refreshSide();
        dirty();
    }
    void acceptBrowser(){
        if(edit==Field::Path){explorePath();return;}
        const auto purpose=browser.purpose;
        fs::path dir=browser.dir;
        vector<wstring> files;
        if(browser.selected.size()==1) {
            auto& row=browser.files[browser.visible[*browser.selected.begin()]];
            if(row.type==FileType::Directory){
                if(folderOnly(purpose))dir=row.path;
                else {goFolder(row.path);return;}
            }
        }
        if(folderOnly(purpose)){
            if(dir.empty()){notify(L"Wybierz folder.",true);return;}
            std::error_code err;
            if(!fs::is_directory(dir,err)){notify(L"Nie można otworzyć tego folderu.",true);return;}
            preferredFolder=dir;
            if(purpose==Purpose::Library||purpose==Purpose::MediaRoot){
                setLibraryRoot(dir,purpose==Purpose::MediaRoot?sideKey:(nav==Nav::Music?1:0));
                browserBack();
            }else{
                hidePanel(true);
                if(purpose==Purpose::SubFolder)loadDirectory(dir,3);else loadDirectory(dir,1);
            }
            return;
        }
        auto name=unquote(input(Field::Name).text);
        if(saving(purpose)){
            if(name.empty()||dir.empty()){notify(L"Wpisz nazwę i wybierz folder.",true);return;}
            fs::path p=name;if(p.is_relative())p=dir/p;
            auto ext=purpose==Purpose::SaveSnapshot?wstring(L".png"):purpose==Purpose::ConvertDest?exportExtension():wstring(L".m3u8");
            if(lower(p.extension().wstring())!=ext)p+=ext;
            if(p.filename().wstring().find_first_of(L"<>:\"/\\|?*")!=wstring::npos){notify(L"Nieprawidłowa nazwa pliku.",true);return;}
            std::error_code ec;
            bool exists=fs::exists(p,ec);
            if(exists&&purpose==Purpose::ConvertDest){notify(L"Wybierz nową nazwę pliku wynikowego.",true);return;}
            if(exists&&browser.overwrite!=p){
                browser.overwrite=p;notify(L"Plik już istnieje. Kliknij „Zastąp”, aby go nadpisać.",true,3600);return;
            }
            if(purpose==Purpose::ConvertDest){convertOutput=p;browserBack();return;}
            bool saved=purpose==Purpose::SavePlaylist?saveList(p,queue.paths(),exists):saveSnapshot(p,exists);
            if(!saved){notify(L"Nie można zapisać pliku w tym folderze.",true);return;}
            preferredFolder=dir;hidePanel(true);notify(L"Zapisano   "+p.filename().wstring(),true);return;
        }
        for(int i:browser.selected){
            auto& row=browser.files[browser.visible[i]];
            if(row.type!=FileType::Directory)files.push_back(row.path.wstring());
        }
        if(files.empty()&&!name.empty()){
            fs::path p=name;if(p.is_relative())p=dir/p;
            std::error_code ec;
            if(fs::is_directory(p,ec)){goFolder(p);return;}
            if(!fs::is_regular_file(p,ec)){notify(L"Nie znaleziono pliku.",true);return;}
            files.push_back(p.wstring());
        }
        if(files.empty()){notify(L"Wybierz plik.",true);return;}
        preferredFolder=dir;
        if(purpose==Purpose::ConvertSource){convertInput=files[0];convertOutput.clear();browserBack();return;}
        if(purpose==Purpose::Subtitle||purpose==Purpose::Audio){
            for(auto& file:files)applySub(file,purpose==Purpose::Subtitle?TrackKind::Sub:TrackKind::Audio);
            browserBack();return;
        }
        if(backPanel==Panel::Playlist){for(auto& file:files)playlistFiles.push_back(file);browserBack();return;}
        bool queueView=backPanel==Panel::Queue&&purpose==Purpose::Enqueue;
        if(queueView)browserBack();else hidePanel(true);
        loadPaths(files,purpose==Purpose::Enqueue);
    }
    void pathBar(Box bar){
        if(edit==Field::Path||browser.trail.empty()){
            editor(Field::Path,bar,L"Ten komputer",0xe8b7);return;
        }
        auto& g=graphics();Key key{A::Edit,int(Field::Path)};
        hit(key,bar,L"Edytuj ścieżkę   ·   Ctrl + L");
        g.fill(bar,0x090909,5);g.stroke(bar,0x313131,5,.38f+hover(key)*.35f);
        g.glyph(0xe8b7,{bar.x+5,bar.y,27,bar.h},16,0x999999);
        float x=bar.x+33,available=bar.w-61,used=0;
        auto& trail=browser.trail;int last=int(trail.size())-1,first=last;
        vector<float> widths(trail.size());
        for(int i=last;i>=0;--i){
            float w=min(available,g.measure(trail[i].first)+16);
            if(i<last&&used+w+16>available)break;
            first=i;widths[i]=w;used+=w+(i<last?16.f:0.f);
        }
        for(int i=first;i<=last;i++){
            if(i>first){chevron({x,bar.y,16,bar.h},false,0x686868);x+=16;}
            Box b{x,bar.y+3,widths[i],bar.h-6};
            float k=i==last?hover(key):react({A::Crumb,i},b,trail[i].second.wstring());
            g.text(trail[i].first,b.pad(7,0),14,blend(i==last?0xe5e5e5:0xbcbcbc,0xffffff,k));
            x+=b.w;
        }
        g.glyph(0xe70f,{bar.r()-28,bar.y,25,bar.h},12,blend(0x737373,accent,hover(key)));
    }
    void paintBrowse(Box b) {
        auto& g=graphics();auto &m=browser;
        drawChrome(b,browseName(m.purpose));
        Box toolbar{b.x+11,b.y+52,b.w-22,38};float y=toolbar.y;
        g.fill({b.x,b.y+48,b.w,48},0x090909);
        bool foldersOnly=folderOnly(m.purpose);
        float filterW=min(212.f,b.w*.24f);
        glyphButton(A::PrevDir,{toolbar.x,y+3,32,32},0xe72b,L"Wstecz",15,false,m.point>0);
        glyphButton(A::NextDir,{toolbar.x+36,y+3,32,32},0xe72a,L"Dalej",15,false,m.point+1<int(m.history.size()));
        glyphButton(A::ParentDir,{toolbar.x+72,y+3,32,32},0xe74a,L"Folder nadrzędny",15,false,!m.dir.empty());
        pathBar({toolbar.x+113,y+2,toolbar.w-filterW-123,34});
        editor(Field::Filter,{toolbar.r()-filterW,y+2,filterW,34},L"Szukaj w folderze",0xe721);
        float leftWidth=b.w>810?199.f:151.f;
        Box rail{b.x+8,b.y+104,leftWidth,b.h-183};
        g.fill(rail,0x191919,6);
        float left=beginScroll(Scroll::Places,rail.pad(4),float(m.places.size()*43)+42);
        g.text(L"Lokalizacje",{rail.x+16,left,rail.w-28,38},13,0x959595);left+=38;
        static constexpr wchar_t icons[]={0xe8b2,0xe8d6,0xe896,0xe7f4,0xe8a5,0xe7f8};
        for(int i=0;i<int(m.places.size());++i){
            auto& [title,path]=m.places[i];Box row{rail.x+5,left+43*i,rail.w-10,40};
            if(!row.intersect(clipBox).valid())continue;
            bool selectedPlace=path==m.dir;
            if(selectedPlace)g.fill(row,0x252525,5);
            float k=react({A::Place,i},row,path.wstring());
            g.glyph(i<6?icons[i]:0xeda2,{row.x+5,row.y,34,row.h},17,selectedPlace?accent:0x9a9a9a);
            g.text(title,{row.x+45,row.y,row.w-47,row.h},14,blend(0xb7b7b7,0xffffff,k));
        }
        endScroll(Scroll::Places);
        Box area{rail.r()+14,rail.y,b.r()-rail.r()-28,rail.h};
        bool showType=area.w>530;
        g.text(L"Nazwa",{area.x+43,area.y,area.w-190,37},13,0x8c8c8c);
        if(showType)g.text(L"Typ",{area.r()-231,area.y,100,37},13,0x8c8c8c);
        g.text(L"Rozmiar",area.pad(30,0).center(area.w-60,37).move(0,-(area.h-37)/2),13,0x8c8c8c,Right);
        separator({area.x,area.y+37,area.w,1});
        Box list{area.x,area.y+41,area.w,area.h-41};
        float start=beginScroll(Scroll::Content,list,m.visible.size()*40.f);
        if(m.visible.empty()){
            auto text=m.pending?L"Wczytywanie…":!m.error.empty()?m.error:foldersOnly?L"Brak podfolderów":L"Brak pasujących plików";
            g.text(text,list.pad(8,0),14,0x959595,Center);
        }
        for(int i=max(0,int((list.y-start)/40));i<int(m.visible.size());++i){
            Box row{list.x,start+i*40,list.w-10,38};if(row.y>=list.b())break;
            auto& file=m.files[m.visible[i]];bool on=m.selected.contains(i);
            if(on)g.fill(row,0x080808,4);
            float k=react({A::File,i},row,file.name);
            if(m.cursor==i&&keyboard)g.stroke(row,accent,4,.85f);
            wchar_t icon=file.type==FileType::Directory?0xe8b7:file.type==FileType::Video?0xe8b2:file.type==FileType::Sound?0xe8d6:
                file.type==FileType::Playlist?0xe90b:file.type==FileType::Subtitle?0xe7f0:0xe8a5;
            g.glyph(icon,{row.x+5,row.y,32,row.h},17,file.type==FileType::Directory?0xb7a088:0x939393);
            g.text(file.name,{row.x+43,row.y,row.w-(showType?279:154),row.h},14,blend(on?0xe9e9e9:0xbababa,0xffffff,k));
            if(showType)g.text(categoryName(file.type),{area.r()-231,row.y,96,row.h},13,0x919191);
            if(file.type!=FileType::Directory)g.text(bytesLabel(file.bytes),{row.r()-121,row.y,95,row.h},13,0x969696,Right);
            if(on)g.checkmark({row.r()-26,row.y,24,row.h},accent);
        }
        endScroll(Scroll::Content);
        float bottom=b.b()-54;
        button(A::Cancel,{b.x+20,bottom,100,34},L"Anuluj");
        wstring confirmLabel=saving(m.purpose)?m.overwrite.empty()?L"Zapisz":L"Zastąp":foldersOnly?L"Wybierz folder":
            m.purpose==Purpose::Enqueue||m.purpose==Purpose::Subtitle||m.purpose==Purpose::Audio?L"Dodaj":L"Otwórz";
        float actionW=foldersOnly?157.f:119.f;
        button(A::Accept,{b.r()-20-actionW,bottom,actionW,34},confirmLabel,true,!m.pending);
        Box field{b.x+135,bottom,b.w-actionW-192,34};
        if(foldersOnly){
            auto name=m.dir.filename().wstring();if(m.selected.size()==1)name=m.files[m.visible[*m.selected.begin()]].name;
            g.text(name,field,14,0xafafaf);
        }else{
            if(!saving(m.purpose)){
                float width=min(161.f,field.w*.36f);
                auto filter=m.showAll?L"Wszystkie":m.purpose==Purpose::Subtitle?L"Napisy":m.purpose==Purpose::Audio?L"Dźwięk":m.purpose==Purpose::Playlist?L"Listy":L"Multimedia";
                combo(A::AllFiles,{field.r()-width,bottom,width,34},filter);
                field.w-=width+10;
            }
            if(m.selected.size()>1)g.text(L"Zaznaczono   "+to_wstring(m.selected.size()),field,14,accent);
            else editor(Field::Name,field,L"Nazwa pliku");
        }
    }
    bool saveSnapshot(const fs::path& destination,bool overwrite) {
        if(!graphics().frame)return false;
        fs::path temp=destination;temp+=L".tmp-"+to_wstring(GetTickCount64());
        try {
            graphics().framePng(temp);
            if(MoveFileExW(temp.c_str(),destination.c_str(),MOVEFILE_WRITE_THROUGH|(overwrite?MOVEFILE_REPLACE_EXISTING:0)))return true;
        }catch(...){}
        DeleteFileW(temp.c_str());return false;
    }
