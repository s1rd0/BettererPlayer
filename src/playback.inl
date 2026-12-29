    void remember(){
        if(!prefs[P::resume]||!current()||isURL(current()->path))return;
        auto& table=prefs.resume;auto key=fileKey(current()->path);
        if(position>=5000&&duration>position+8000)table[key]=position;
        else table.erase(key);
        if(table.size()>500)table.erase(table.begin());
        dirty();
    }
    void clearVideo(){
        if(output)graphics().frame.Reset();
        info={};duration=position=displayTime=0;pendingSeek=seekAfterPlay=-1;
        aTime=bTime=-1;initialized=false;metadataPending=false;trackDirty=true;pendingSub=-2;
        for(auto& list:tracks)list.clear();
        chapters.clear();
        for(auto& i:selected)i=-1;
        hoverPicture={};hoverMs=requestedMs=-1;
        error=false;errorDetail.clear();
    }
    void stopPlayback(bool savePosition=true) {
        if(savePosition)remember();
        engine.stop();
        clearVideo();running=paused=opening=false;stopped=true;lastState=libvlc_Stopped;
        forceBars=false;minimizedPause=false;pauseAfterPlay=false;
        if(wnd&&!offscreen)SetThreadExecutionState(ES_CONTINUOUS);
        invalidate();
    }
    bool playIndex(int index,i64 start=-1,bool pausedStart=false,bool rememberOld=true){
        if(!queue.valid(index))return false;
        if(rememberOld)remember();
        clearVideo();queue.index=index;
        auto& path=current()->path;
        if(wnd&&!offscreen)SetWindowTextW(wnd,(fileTitle()+L"  –  "+Title).c_str());
        if(start<0&&prefs[P::resume]&&!isURL(path)) {
            auto it=prefs.resume.find(fileKey(path));
            if(it!=prefs.resume.end())start=it->second;
        }
        deferredSubs=current()->subtitles;deferredAudio=current()->audio;
        seekAfterPlay=start;pauseAfterPlay=pausedStart;
        bool ok=false;
        if(path==L"dshow://")ok=engine.openCamera(trim(input(Field::CaptureDevice).text),trim(input(Field::CaptureMic).text),prefs);
        else if(isURL(path)&&!discURL(path)&&(!prefs[P::allowNetwork]||!streamURL(path))){
            engine.stop();errorDetail=L"To źródło jest wyłączone lub ma nieobsługiwany adres.";
        }else ok=engine.open(path,prefs);
        openTime=now;lastActivity=now;
        running=paused=false;opening=ok;error=!ok;stopped=!ok;
        lastState=libvlc_NothingSpecial;trackDirty=true;
        if(!ok){
            if(errorDetail.empty())errorDetail=L"Nie można otworzyć tego pliku.";
            notify(errorDetail,true);return false;
        }
        if(prefs[P::fullStart]&&!fullscreen&&!offscreen&&!mini)toggleFull();
        if(expanded&&ui.panel==Panel::None)toggleSide(false);
        if(ui.panel==Panel::Queue)scroll(Scroll::Content).makeVisible(index*46.f,46);
        dirty();return true;
    }
    void reloadMedia(){
        if(!current()||!active()||current()->path==L"dshow://")return;
        auto time=position;bool wasPaused=paused;
        playIndex(queue.index,time,wasPaused,false);
        notify(L"Zastosowano ustawienia odtwarzania");
    }
    void togglePlay(){
        if(playing()||paused){
            if(opening){pauseAfterPlay=!pauseAfterPlay;return;}
            if(!engine.api.v_media_player_can_pause(engine.mp)&&!paused){notify(L"Tego źródła nie można wstrzymać.",true);return;}
            engine.pause(!paused);paused=!paused;running=!paused;
            if(paused)lastActivity=now;
        }else if(!queue.items.empty())playIndex(queue.valid(queue.index)?queue.index:0,-1,false,false);
        else browse(Purpose::Media,{});
        invalidate();
    }
    void stepQueue(int delta,bool autoStep=false) {
        int i=queue.next(delta,prefs,autoStep);
        if(i<0){stopPlayback(false);return;}
        playIndex(i,autoStep?0:-1,false,!autoStep);
    }
    void seekTo(i64 time,bool feedback=false){
        if(!active()||duration<=0)return;
        time=clamp<i64>(time,0,max<i64>(0,duration-1));
        if(!engine.seek(time)){notify(L"To źródło nie obsługuje przewijania.",true);return;}
        displayTime=position=pendingSeek=time;seekUntil=now+720;
        if(feedback)notify(timestamp(time,duration>=3600000)+L"   /   "+timestamp(duration),false,1050);
        invalidate();
    }
    void setInterval(bool end) {
        if(!active()||duration<=0)return;
        if(!end){aTime=displayTime;bTime=-1;notify(L"Początek pętli A   "+timestamp(aTime));}
        else if(aTime>=0&&displayTime>aTime+250){bTime=displayTime;notify(L"Pętla A–B   "+timestamp(aTime)+L"  –  "+timestamp(bTime));}
        else notify(L"Najpierw ustaw początek A przed końcem B.",true);
    }
    void addMark() {
        if(!current()||duration<=0){notify(L"Otwórz plik, aby dodać zakładkę.",true);return;}
        auto& v=current()->marks;
        wstring name=trim(input(Field::MarkName).text);
        if(name.empty())name=L"Zakładka "+to_wstring(v.size()+1);
        v.push_back({displayTime,name});
        std::stable_sort(v.begin(),v.end(),[](auto& a,auto& b){return a.time<b.time;});
        input(Field::MarkName).assign(L"");notify(L"Dodano zakładkę   "+timestamp(displayTime));invalidate();
    }
    void applySub(const wstring &path,TrackKind kind=TrackKind::Sub) {
        if(!current()||!active()){notify(L"Najpierw otwórz film.",true);return;}
        auto& list=kind==TrackKind::Sub?current()->subtitles:current()->audio;
        if(kind==TrackKind::Sub&&engine.hardware){
            prefs.set(P::subEnabled,1);
            if(std::find(list.begin(),list.end(),path)==list.end())list.push_back(path);
            reloadMedia();return;
        }
        bool ok=true;
        if(opening){
            auto& pending=kind==TrackKind::Sub?deferredSubs:deferredAudio;
            if(std::find(pending.begin(),pending.end(),path)==pending.end())pending.push_back(path);
        }
        else ok=engine.addSlave(path,kind);
        if(ok) {
            if(std::find(list.begin(),list.end(),path)==list.end())list.push_back(path);
            if(kind==TrackKind::Sub)prefs.set(P::subEnabled,1);
            notify(kind==TrackKind::Sub?L"Dodano napisy":L"Dodano dźwięk");
            trackDirty=true;lastTrackUpdate=0;dirty();
        }else notify(L"Nie można dodać ścieżki.",true);
    }
    void refreshTracks(){
        for(int i=0;i<3;i++){
            tracks[i]=engine.tracks(TrackKind(i));selected[i]=engine.selected(TrackKind(i));
        }
        if(active()&&(chapters.empty()||ui.panel==Panel::Queue))chapters=engine.chapterInfo();
        trackDirty=false;lastTrackUpdate=now;
    }
    bool chooseTrack(TrackKind kind,int id,bool inform=true) {
        if(!active())return false;
        if(kind==TrackKind::Sub&&id>=0&&engine.hardware){
            prefs.set(P::subEnabled,1);reloadMedia();pendingSub=id;return true;
        }
        if(!engine.select(kind,id)) {notify(L"Nie można zmienić ścieżki.",true);return false;}
        if(kind==TrackKind::Sub)prefs.set(P::subEnabled,id!=-1);
        selected[int(kind)]=id;trackDirty=true;
        if(inform) {
            wstring label=kind==TrackKind::Sub?L"Napisy":kind==TrackKind::Audio?L"Dźwięk":L"Obraz";
            for(auto& t:tracks[int(kind)])if(t.id==id)label+=L"   "+t.name;
            notify(label);
        }
        dirty();return true;
    }
    void cycleTrack(TrackKind kind,bool disable=false){
        if(!active()){notify(L"Brak otwartego materiału.",true);return;}
        refreshTracks();auto& all=tracks[int(kind)];
        vector<int> ids;
        for(auto& x:all)if(kind==TrackKind::Sub||x.id!=-1)ids.push_back(x.id);
        if(ids.empty()||(ids.size()==1&&ids.front()==-1)){notify(L"Brak ścieżek do wyboru.");return;}
        auto pos=std::find(ids.begin(),ids.end(),selected[int(kind)]);
        chooseTrack(kind,disable&&selected[int(kind)]!=-1?-1:pos==ids.end()||++pos==ids.end()?ids.front():*pos);
    }
    void changeVolume(int v,bool feedback=true) {
        prefs.set(P::volume,clamp(v,0,prefs[P::boost]?200:100));
        if(v>0)prefs.set(P::mute,0);
        engine.volume(prefs);
        if(feedback)notify(L"Głośność   "+to_wstring(prefs[P::volume])+L"%",false,1100);
        dirty();
    }
    void updateMedia() {
        if(!engine.mp||!active())return;
        auto state=engine.state();
        if(state==libvlc_Error||(state==libvlc_Ended&&!initialized)||(state==libvlc_Stopped&&!initialized&&now-openTime>1200)){
            error=true;errorDetail=L"Nie można odtworzyć źródła. Sprawdź plik lub adres.";
            opening=paused=running=false;stopped=true;
            if(wnd&&!offscreen)SetThreadExecutionState(ES_CONTINUOUS);
            invalidate();return;
        }
        if(state==libvlc_Ended&&initialized) {
            if(current())prefs.resume.erase(fileKey(current()->path));
            stepQueue(1,true);return;
        }
        if(state==libvlc_Stopped&&initialized){stopPlayback(false);return;}
        bool changed=state!=lastState;
        if(state==libvlc_Playing||state==libvlc_Paused){
            paused=state==libvlc_Paused;running=!paused;opening=false;stopped=false;
            if(!initialized){
                initialized=true;engine.applyRunning(prefs);
                info=engine.info();metadataPending=true;
                if(current())prefs.addRecent(current()->path);
                for(auto& file:deferredSubs)engine.addSlave(file);
                for(auto& file:deferredAudio)engine.addSlave(file,TrackKind::Audio);
                deferredSubs.clear();deferredAudio.clear();
                dirty();
            }
            if(metadataPending&&now-openTime>750){
                info=engine.info();metadataPending=false;engine.delays(prefs);
                if(!prefs[P::subEnabled])engine.select(TrackKind::Sub,-1);
                else if(pendingSub>=0){engine.select(TrackKind::Sub,pendingSub);pendingSub=-2;}
                trackDirty=true;
            }
            auto length=engine.length();
            if(length>0){duration=length;if(current())current()->duration=duration;}
            if(seekAfterPlay>=0&&(duration>0||now-openTime>1200)){
                if(seekAfterPlay>0&&seekAfterPlay<duration-250)seekTo(seekAfterPlay);
                seekAfterPlay=-1;
            }
            if(pauseAfterPlay&&seekAfterPlay<0&&now-openTime>150){pauseAfterPlay=false;engine.pause(true);}
            auto currentTime=engine.position();
            if(pendingSeek>=0&&(std::abs(currentTime-pendingSeek)<500||now>=seekUntil))pendingSeek=-1;
            if(currentTime>=0&&pendingSeek<0)position=currentTime;
            if(pressed.key.a!=A::Seek&&pressed.key.a!=A::MiniSeek)displayTime=position;
            if(bTime>0&&position>=bTime&&running)seekTo(aTime);
            if(trackDirty||(now-lastTrackUpdate>550&&(ui.panel==Panel::Tracks||ui.panel==Panel::Quick||ui.panel==Panel::Info||(ui.panel==Panel::Queue&&ui.tab==2))))refreshTracks();
        }
        if(changed) {
            lastState=state;
            if(wnd&&!offscreen)SetThreadExecutionState(running?(ES_CONTINUOUS|ES_SYSTEM_REQUIRED|ES_DISPLAY_REQUIRED):ES_CONTINUOUS);
            invalidate();
        }
    }
    void loadPaths(const vector<wstring>& paths,bool append=false,bool forcePlay=false) {
        vector<wstring> list,subs;
        for(const auto& raw:paths) {
            auto file=unquote(raw);if(file.empty())continue;
            if(isURL(file)){if((streamURL(file)&&prefs[P::allowNetwork])||discURL(file))list.push_back(file);continue;}
            fs::path p=file;std::error_code ec;
            if(p.is_relative())p=fs::absolute(p,ec);
            if(ec)continue;
            if(fs::is_directory(p,ec)){
                if(paths.size()==1){loadDirectory(p,append?2:1);return;}
                auto job=Listing{};job.dir=p;job.mediaOnly=true;
                for(auto& row:enumerate(std::move(job)).files)list.push_back(row.path.wstring());
                continue;
            }
            auto type=fileType(p);
            if(type==FileType::Subtitle)subs.push_back(p.wstring());
            else if(type==FileType::Playlist) {
                auto items=importList(p);
                for(auto& item:items)if(!isURL(item)||prefs[P::allowNetwork])list.push_back(std::move(item));
            }else list.push_back(p.wstring());
        }
        if(!list.empty()){
            if(!append){stopPlayback();queue.clear();scroll(Scroll::Content).pos=0;thumbs.cancel();cache.clear();}
            int at=queue.add(list);
            if(!queue.valid(at)){notify(L"Kolejka jest pełna.",true);return;}
            if(forcePlay||(!append&&prefs[P::autoplay]))playIndex(at,-1,false,false);
            else {if(!current())queue.index=at;notify(L"Dodano do kolejki   "+to_wstring(list.size()));}
            if(!expanded&&nav==Nav::Home)refreshSide();
            dirty();
        }
        if(subs.empty()&&list.empty())notify(L"Nie znaleziono multimediów.",true);
        for(auto& file:subs)applySub(file);
    }
    void removeQueue(int i) {
        if(!queue.valid(i))return;
        bool wasCurrent=i==queue.index,wasActive=active();
        if(wasCurrent)stopPlayback();
        queue.erase(i);
        if(wasCurrent&&!queue.items.empty()){queue.index=min(i,queue.count()-1);if(wasActive)playIndex(queue.index,-1,false,false);}
        if(!current()&&wnd&&!offscreen)SetWindowTextW(wnd,Title);
        if(nav==Nav::Home)refreshSide();
        dirty();
    }
    void toggleFavorite(const wstring& path){
        if(isURL(path)){notify(L"Do ulubionych można dodać plik lokalny.");return;}
        auto& f=prefs.favorites;auto it=std::find(f.begin(),f.end(),path);
        if(it==f.end()){f.push_back(path);notify(L"Dodano do ulubionych");}
        else{f.erase(it);notify(L"Usunięto z ulubionych");}
        if(nav==Nav::Home)refreshSide();dirty();
    }
    Thumb* preview(const wstring &path,bool wantPicture) {
        if(isURL(path)||path.starts_with(L"\\\\")||!playable(fileType(path)))return nullptr;
        auto& item=cache[path];item.used=now;
        if(!item.asked||(wantPicture&&!item.imageAsked)){
            item.asked=true;item.imageAsked|=wantPicture;
            thumbs.request(path,wantPicture);
        }
        return &item;
    }
    void pollThumbnails() {
        auto done=thumbs.poll();if(done.empty())return;
        auto& g=graphics();
        for(auto& d:done){
            if(d.position>=0&&d.position!=requestedMs)continue;
            Thumb& t=d.position>=0?hoverPicture:cache[d.path];
            if(d.duration>0)t.duration=d.duration;
            t.used=now;t.asked=true;
            if(!d.pixels.empty()){t.bmp=g.bitmap(d.w,d.h,d.pixels.data());t.w=d.w;t.h=d.h;t.imageAsked=true;}
        }
        if(cache.size()>180){
            vector<std::pair<double,wstring>> ages;for(auto& it:cache)ages.emplace_back(it.second.used,it.first);
            std::sort(ages.begin(),ages.end());
            for(size_t i=0;i<ages.size()-140;i++)cache.erase(ages[i].second);
        }
        invalidate();
    }
    void poll() {
        updateMedia();
        if(sleepUntil>0&&now>=sleepUntil){sleepUntil=0;stopPlayback();notify(L"Wyłącznik czasowy zatrzymał odtwarzanie.",true);}
        if(exportJob.active()&&exportJob.update()){
            if(exportJob.complete)notify(L"Zakończono konwersję.",true);
            else notify(exportJob.error,true);
        }
        if(hot.a==A::Seek&&current()&&prefs[P::timelinePreview]&&hoverMs>=0&&requestedMs!=hoverMs&&now-hoverAt>130&&!isURL(current()->path)){
            requestedMs=hoverMs;thumbs.request(current()->path,true,requestedMs);
        }
        if(clickDeadline&&now>=clickDeadline){
            clickDeadline=0;if(ui.panel==Panel::None&&active())togglePlay();
        }
        if(shouldSave&&saveAt>0&&now>=saveAt&&!pressed.key&&!testing)save();
    }
