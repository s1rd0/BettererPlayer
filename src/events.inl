    void initKeys(){
        auto add=[&](wstring group,wstring name,int code,Key command,bool ctrl=false,bool shift=false,bool alt=false){
            keys.push_back({std::move(group),std::move(name),{code,ctrl,shift,alt},command});
        };
        auto basic=L"Podstawowe",play=L"Odtwarzanie",tracksGroup=L"Obraz i dźwięk",other=L"Okna";
        add(basic,L"Otwórz plik",'O',A::Folder,true);
        add(basic,L"Otwórz folder",'F',{A::Browse,int(Purpose::Folder)},true);
        add(basic,L"Otwórz strumień",'N',{A::Show,int(Panel::Network)},true);
        add(basic,L"Otwórz płytę",'D',{A::Show,int(Panel::Disc)},true);
        add(basic,L"Urządzenie przechwytujące",'C',{A::Show,int(Panel::Capture)},true);
        add(basic,L"Konwertuj",'R',{A::Show,int(Panel::Convert)},true);
        add(basic,L"Pełny ekran",'F',A::Fullscreen);
        add(basic,L"Czas odtwarzania",'T',{A::Action,ShowTime});
        add(basic,L"Pokaż paski w trybie pełnoekranowym",'I',{A::Action,ToggleControls});
        add(play,L"Odtwarzanie i pauza",VK_SPACE,A::Play);
        add(play,L"Stop",'S',A::Stop);
        add(play,L"Następny plik",'N',A::Next);add(play,L"Poprzedni plik",'P',A::Prev);
        add(play,L"Przejdź do czasu",'T',{A::Show,int(Panel::Jump)},true);
        add(play,L"Do tyłu",VK_LEFT,{A::Action,JumpBack});add(play,L"Do przodu",VK_RIGHT,{A::Action,JumpForward});
        add(play,L"Cofnij o 3 sekundy",VK_LEFT,{A::Action,BackSmall},false,true);
        add(play,L"Przewiń o 3 sekundy",VK_RIGHT,{A::Action,ForwardSmall},false,true);
        add(play,L"Cofnij o minutę",VK_LEFT,{A::Action,BackLarge},true);
        add(play,L"Przewiń o minutę",VK_RIGHT,{A::Action,ForwardLarge},true);
        add(play,L"Wolniej",VK_OEM_MINUS,{A::Action,Slower});add(play,L"Szybciej",VK_OEM_PLUS,{A::Action,Faster});
        add(play,L"Normalne tempo",VK_OEM_PLUS,{A::Action,NormalSpeed},true);
        add(play,L"Następna klatka",'E',{A::Action,FrameStep});
        add(play,L"Dodaj zakładkę",'B',A::AddMark,true,true);
        add(play,L"Początek pętli A",'A',A::IntervalA,true,true);
        add(play,L"Koniec pętli B",'D',A::IntervalB,true,true);
        add(play,L"Wyłącz pętlę A–B",'X',A::IntervalClear,true,true);
        add(tracksGroup,L"Głośniej",VK_UP,{A::Action,Louder});add(tracksGroup,L"Ciszej",VK_DOWN,{A::Action,Quieter});
        add(tracksGroup,L"Wyciszenie",'M',A::Mute);add(tracksGroup,L"Zmień ścieżkę audio",'B',{A::Action,TrackAudio});
        add(tracksGroup,L"Wybierz kolejne napisy",'V',{A::Action,TrackSub});
        add(tracksGroup,L"Włącz lub wyłącz napisy",'V',{A::Action,SubOff},false,true);
        add(tracksGroup,L"Otwórz napisy z pliku",'V',A::AddSub,true);
        add(tracksGroup,L"Przyspiesz napisy o 50 ms",'G',{A::Action,AdvanceSub});
        add(tracksGroup,L"Opóźnij napisy o 50 ms",'H',{A::Action,DelaySub});
        add(tracksGroup,L"Przyspiesz dźwięk o 50 ms",'J',{A::Action,AdvanceAudio});
        add(tracksGroup,L"Opóźnij dźwięk o 50 ms",'K',{A::Action,DelayAudio});
        add(tracksGroup,L"Zapisz klatkę",'S',A::Snapshot,false,true);
        add(other,L"Menu główne",'M',A::ToggleMenu,false,false,true);
        add(other,L"Biblioteka",'B',A::Sidebar,true);
        add(other,L"Kolejka",'L',A::Queue,true);
        add(other,L"Zapisz kolejkę",'S',A::SavePlaylist,true);
        add(other,L"Preferencje",'P',{A::Preferences,int(Page::General)},true);
        add(other,L"Ustawienia ShockGlass",'G',{A::Preferences,int(Page::Glass)},true);
        add(other,L"Informacje o multimediach",'I',A::Info,true);
        add(other,L"Miniodtwarzacz",'M',A::MiniMode,true);
        add(other,L"Zawsze na wierzchu",'T',A::TogglePin,true,true);
        add(other,L"Skróty klawiaturowe",VK_F1,A::Hotkeys);
        add(other,L"O programie",VK_F1,A::About,false,true);
        add(other,L"Zakończ",'Q',{A::Action,ExitPlayer},true);
        defaultKeys=keys;
        std::ifstream in(prefs.dir/L"keys.txt",std::ios::binary);
        int n,value;while(in>>n>>value)if(n>=0&&n<int(keys.size())&&value>=0&&value<2048)keys[n].key=Binding::unpack(value);
    }
    void saveKeys(){
        std::ostringstream s;
        for(int i=0;i<int(keys.size());++i)s<<i<<" "<<keys[i].key.pack()<<"\n";
        writeAtomic(prefs.dir/L"keys.txt",s.str());
    }
    wstring shortcutLabel(Key key,wstring fallback={})const{
        for(auto& k:keys)if(k.command==key)return k.key.code?k.key.label():L"";
        if(key==Key{A::Browse,int(Purpose::Media)})return shortcutLabel(A::Folder,fallback);
        return fallback;
    }
    void focusField(Field f,bool all=true){
        edit=f;blink=now;focus={};keyboard=false;if(all)input(edit).selectAll();invalidate();
    }
    void edited(Field field){
        blink=now;
        if(field==Field::Name){browser.overwrite.clear();browser.selected.clear();browser.cursor=-1;}
        if(field==Field::Filter){browser.filter(input(field).text);scroll(Scroll::Content).pos=0;input(Field::Name).assign(L"");}
        if(field==Field::PrefSearch||field==Field::HelpSearch)scroll(Scroll::Content).pos=0;
        if(field==Field::SideSearch){filterSide();scroll(Scroll::Side).pos=0;}
        invalidate();
    }
    void editPoint(float x,float y,bool shift){
        if(edit==Field::None)return;
        auto& e=input(edit);auto& g=graphics();
        int start=0,end=e.size();
        if(edit==Field::URL){
            int line=max(0,int((y-editBox.y-6)/24));
            while(line-->0){auto pos=e.text.find(L'\n',start);if(pos==wstring::npos)break;start=int(pos+1);}
            auto pos=e.text.find(L'\n',start);if(pos!=wstring::npos)end=int(pos);
        }
        int lo=start,hi=end;float v=x-editBox.x+e.offset;
        auto widthOf=[&](int n){return g.measure(wstring_view(e.text).substr(start,n-start));};
        while(lo<hi){int mid=(lo+hi)/2;if(widthOf(mid)<v)lo=mid+1;else hi=mid;}
        if(lo>start&&v<(widthOf(lo)+widthOf(lo-1))*.5f)--lo;
        if(lo<e.size()&&IS_LOW_SURROGATE(e.text[lo]))++lo;
        e.move(lo,shift);blink=now;invalidate();
    }
    void typeChar(wchar_t ch){
        if(edit==Field::None||recordingKey>=0||ch<32||ch==127)return;
        input(edit).replace(wstring(1,ch),edit==Field::URL);edited(edit);
    }
    void keyFocus(bool backwards){
        vector<Key> list;bool layer=ui.panel==Panel::None;
        for(auto& h:hits){
            if(h.key.a==A::Background&&h.b.intersect(ui.rect).w>=ui.rect.w-4)layer=true;
            if(choice.shown()&&h.key.a!=A::Pick)continue;
            if(layer&&h.keyboard&&h.key&&h.key.a!=A::Background)list.push_back(h.key);
        }
        if(list.empty())return;
        Key prior=edit!=Field::None?Key{A::Edit,int(edit)}:focus;
        auto it=std::find(list.begin(),list.end(),prior);
        int idx=it==list.end()?(backwards?int(list.size())-1:0):(int(it-list.begin())+(backwards?-1:1)+int(list.size()))%int(list.size());
        edit=Field::None;keyboard=true;focus=list[idx];
        if(focus.a==A::Edit){edit=Field(focus.i);input(edit).selectAll();blink=now;}
        invalidate();
    }
    bool keyDown(int vk,bool ctrl,bool shift,bool alt,bool repeat=false) {
        lastActivity=now;
        if(recordingKey>=0){
            if(vk==VK_ESCAPE){recordingKey=-1;invalidate();return true;}
            if(vk==VK_SHIFT||vk==VK_CONTROL||vk==VK_MENU||vk==VK_LWIN||vk==VK_RWIN)return true;
            if((alt&&vk==VK_F4)||vk==VK_TAB||vk==VK_RETURN){notify(L"Wybierz inny skrót.",true);return true;}
            auto candidate=vk==VK_DELETE?Binding{}:Binding{vk,ctrl,shift,alt};
            for(int i=0;i<int(keys.size());i++)if(i!=recordingKey&&candidate.code&&candidate==keys[i].key){
                notify(L"Skrót jest zajęty   ·   "+keys[i].name,true);return true;
            }
            keys[recordingKey].key=candidate;recordingKey=-1;dirty();return true;
        }
        // Windows reports AltGr as Ctrl+Alt. Leave input such as ą, ć, ł
        // for WM_CHAR instead of invoking Ctrl+A, Ctrl+C or Ctrl+L.
        if(edit!=Field::None&&ctrl&&alt&&vk>='A'&&vk<='Z')return true;
        if(ui.panel==Panel::Browse&&!choice.shown()){
            if(vk==VK_ESCAPE&&edit==Field::Path){
                input(Field::Path).assign(browser.dir.wstring());edit=Field::None;focus={};invalidate();return true;
            }
            if((ctrl&&vk=='L')||(alt&&vk=='D')||vk==VK_F6){focusField(Field::Path);return true;}
            if(ctrl&&vk=='F'){focusField(Field::Filter);return true;}
            if(alt&&(vk==VK_LEFT||vk==VK_RIGHT||vk==VK_UP)){
                act(vk==VK_LEFT?A::PrevDir:vk==VK_RIGHT?A::NextDir:A::ParentDir);return true;
            }
        }
        if(vk==VK_ESCAPE){
            if(edit==Field::SideSearch){sideSearch=false;input(edit).assign(L"");edit=Field::None;filterSide();invalidate();}
            else cancelCurrent();return true;
        }
        if(choice.shown()){
            if(vk==VK_UP||vk==VK_DOWN){
                auto n=int(choice.options.size());choice.current=(choice.current+(vk==VK_UP?-1:1)+n)%n;keyboard=true;
                scroll(Scroll::Choice).makeVisible(choice.current*41.f,41);invalidate();
            }else if(vk==VK_RETURN&&choice.current>=0)act({A::Pick,choice.current});
            else if(vk==VK_TAB)keyFocus(shift);
            return true;
        }
        if(vk==VK_TAB){keyFocus(shift);return true;}
        if(edit!=Field::None){
            if(vk==VK_RETURN){
                if(edit==Field::URL&&!ctrl){input(edit).replace(L"\n",true);edited(edit);}
                else if(edit==Field::MarkName)addMark();
                else if(edit==Field::Filter&&browser.visible.size()==1)selectFile(0,false,false,true);
                else if(edit==Field::PrefSearch||edit==Field::HelpSearch||edit==Field::SideSearch)edit=Field::None;
                else acceptDialog();
                return true;
            }
            if(input(edit).key(wnd,vk,ctrl,shift,edit==Field::URL)){
                if(vk==VK_BACK||vk==VK_DELETE||(ctrl&&(vk=='V'||vk=='X')))edited(edit);
                else {blink=now;invalidate();}
                return true;
            }
            return true;
        }
        if(keyboard&&focus&&(vk==VK_RETURN||vk==VK_SPACE)){
            if(focus.a==A::File)act({A::FileEnter,focus.i});else act(focus,findBox(focus));return true;
        }
        if(keyboard&&focus.a==A::Setting&&focus.j<=-100000&&(vk==VK_LEFT||vk==VK_RIGHT)){
            P p=P(focus.i);changeSetting(p,prefs[p]+(vk==VK_LEFT?-1:1)*(-100000-focus.j));return true;
        }
        if(ui.panel==Panel::Browse){
            if(vk==VK_BACK){goParent();return true;}
            if(ctrl&&vk=='A'&&(browser.purpose==Purpose::Media||browser.purpose==Purpose::Enqueue||browser.purpose==Purpose::Subtitle)){
                browser.selected.clear();for(int i=0;i<int(browser.visible.size());i++)if(browser.files[browser.visible[i]].type!=FileType::Directory)browser.selected.insert(i);
                invalidate();return true;
            }
            if((vk==VK_UP||vk==VK_DOWN||vk==VK_HOME||vk==VK_END)&&!browser.visible.empty()){
                int n=vk==VK_HOME?0:vk==VK_END?int(browser.visible.size())-1:clamp(browser.cursor+(vk==VK_UP?-1:1),0,int(browser.visible.size())-1);
                keyboard=true;selectFile(n,ctrl,shift);scroll(Scroll::Content).makeVisible(n*40.f,40);return true;
            }
            if(vk==VK_RETURN){acceptBrowser();return true;}
        }
        if(ui.panel!=Panel::None&&(vk==VK_PRIOR||vk==VK_NEXT)){
            auto &s=scroll(ui.panel==Panel::Menu?Scroll::Popup:Scroll::Content);
            s.set(s.pos+(vk==VK_PRIOR?-1.f:1.f)*s.box.h*.86f);invalidate();return true;
        }
        if(isModal(ui.panel)){
            if(ctrl&&vk=='F'&&ui.panel==Panel::Prefs)focusField(Field::PrefSearch);
            if(vk==VK_RETURN&&ui.panel==Panel::Onboard)act(A::WelcomeNext);
            if(vk==VK_RETURN&&ui.panel==Panel::Confirm)act(A::Confirm);
            return true;
        }
        if(vk==VK_RETURN&&!ctrl&&!alt){toggleFull();return true;}
        if(!prefs[P::shortcuts])return false;
        if(vk>='0'&&vk<='9'&&!ctrl&&!alt&&!shift&&duration>0){seekTo(duration*(vk-'0')/10,true);return true;}
        Binding binding{vk,ctrl,shift,alt};
        for(auto& entry:keys)if(entry.key==binding){
            if(!repeat||entry.command.a==A::Action)act(entry.command);return true;
        }
        return false;
    }
    bool adjustable(Key key)const{
        return key.a==A::Seek||key.a==A::MiniSeek||key.a==A::Volume||key.a==A::EqBand||
            (key.a==A::Setting&&key.j<-100000)||key.a==A::ScrollBar;
    }
    void slide(const Hit& item,float x,float y,bool commit){
        Key key=item.key;Box b=item.b;
        if(!b.valid())return;
        if(key.a==A::Seek||key.a==A::MiniSeek) {
            if(duration<=0)return;
            float pad=key.a==A::Seek?6.f:2.f;
            displayTime=i64(sat((x-b.x-pad)/max(1.f,b.w-pad*2))*duration);
            if(commit||now-seekStep>105){seekTo(displayTime);seekStep=now;}
        }else if(key.a==A::Volume) {
            changeVolume(int(std::round(sat((x-b.x-2)/85)*(prefs[P::boost]?200:100))),false);
        }else if(key.a==A::ScrollBar){
            auto& sc=scroll(Scroll(key.i));
            sc.set(sc.limit*sat((y-scrollGrab-sc.box.y)/max(1.f,sc.box.h-sc.bar.h)));
        }else if(key.a==A::EqBand){
            int db=clamp(int(std::round((b.cy()-y)/max(1.f,b.h*.5f-5)*200)),-200,200);
            if(!key.i)prefs.set(P::eqGain,db);else prefs.eq[key.i-1]=db;
            prefs.set(P::eqOn,1);eqPreset=-1;engine.eq(prefs);dirty();
        }else if(key.a==A::Setting) {
            P k=P(key.i);auto range=Settings::range(k);
            int step=-key.j-100000;
            float pct=sat((x-b.x-4)/max(1.f,b.w-8));
            int value=range.lo+int(std::round((range.hi-range.lo)*pct/step))*step;
            if(pct>=1)value=range.hi;
            changeSetting(k,value,commit);
        }
        invalidate();
    }
    void mouseMove(float x,float y){
        bool moved=x!=mx||y!=my;
        if(moved){lastActivity=now;keyboard=false;focus={};}
        mx=x;my=y;
        auto found=findHit(x,y);
        changeHot(found.key);
        if(pressed.key&&moved){
            if(std::hypot(downX-x,downY-y)>4)dragging=true;
            if(adjustable(pressed.key))slide(pressed,x,y,false);
            if(dragging&&pressed.key.a==A::Edit&&edit!=Field::None)editPoint(x,y,true);
            if(dragging&&pressed.key.a==A::Drag&&queue.count()){
                auto& sc=scroll(Scroll::Content);
                if(y<sc.box.y+12)sc.set(sc.pos-8);
                if(y>sc.box.b()-12)sc.set(sc.pos+8);
                dragTarget=clamp(int((y-sc.box.y+sc.pos)/46),0,queue.count()-1);
            }
        }
        if(moved&&(hot.a==A::Seek||hot.a==A::QueueItem||hot.a==A::Volume||pressed.key||mini||barHidden||expanded))invalidate();
    }
    void mouseDown(float x,float y,bool ctrl=false,bool shift=false,bool twice=false) {
        mx=downX=x;my=downY=y;lastActivity=now;keyboard=false;focus={};dragging=false;dragTarget=-1;
        if(wnd&&!offscreen)SetFocus(wnd);
        auto h=findHit(x,y);
        if(choice.shown()&&h.key.a!=A::Pick&&!(h.key.a==A::ScrollBar&&h.key.i==int(Scroll::Choice))){
            choice.clear();pressed={};invalidate();return;
        }
        if(ui.panel!=Panel::None&&!ui.rect.has(mx,my)&&!ui.closing){
            if(isModal(ui.panel)){pressed={};invalidate();return;}
            if(h.key.a!=A::Gear&&h.key.a!=A::Subtitles&&h.key.a!=A::Sound&&h.key.a!=A::Queue&&h.key.a!=A::ToggleMenu){
                hidePanel();
                if(h.key.a==A::Video||!h.key){pressed={};return;}
            }
        }
        if(h.key.a!=A::Edit&&!(edit==Field::Path&&h.key.a==A::Accept))edit=Field::None;
        if(recordingKey>=0&&h.key.a!=A::EditKey)recordingKey=-1;
        if(twice){
            if(h.key.a==A::Video&&prefs[P::dblFull]){clickDeadline=0;pressed={};toggleFull();return;}
            if(h.key.a==A::File){pressed={};selectFile(h.key.i,ctrl,shift,true);return;}
            if(h.key.a==A::Edit){input(Field(h.key.i)).selectAll();pressed={};invalidate();return;}
            if(h.key.a==A::Setting&&h.key.j<=-100000){auto p=P(h.key.i);changeSetting(p,Settings::range(p).def);pressed={};return;}
            if(h.key.a==A::EqBand){slide(h,x,h.b.cy(),true);pressed={};return;}
        }
        pressed=h;
        if(h.key.a==A::Edit){
            Field f=Field(h.key.i);bool was=edit==f;
            focusField(f,!was&&f==Field::Path);
            editBox=h.b.pad(12,0);
            if(f==Field::Filter||f==Field::SideSearch||f==Field::HelpSearch||f==Field::PrefSearch||f==Field::Path||f==Field::Jump)editBox.x=h.b.x+36;
            if(was||f!=Field::Path)editPoint(x,y,shift&&was);
        }
        if(h.key.a==A::ScrollBar)scrollGrab=y-h.b.y;
        if(adjustable(h.key))slide(h,x,y,false);
        if(pressed.key&&wnd&&!offscreen)SetCapture(wnd);
        invalidate();
    }
    void mouseUp(float x,float y,bool ctrl=false,bool shift=false) {
        mx=x;my=y;lastActivity=now;Hit item=pressed;bool moved=dragging;int target=dragTarget;
        pressed={};dragging=false;dragTarget=-1;
        if(wnd&&!offscreen&&GetCapture()==wnd)ReleaseCapture();
        if(!item.key)return;
        if(adjustable(item.key))slide(item,x,y,true);
        else if(item.key.a==A::Drag&&moved&&target>=0){
            queue.move(item.key.i,target);dirty();
        }
        else if(item.key.a!=A::Edit&&item.b.has(x,y)&&findHit(x,y).key==item.key){
            act(item.key,item.b,ctrl,shift);
        }
        invalidate();
    }
    void wheel(int delta,float x,float y,bool ctrl=false) {
        lastActivity=now;keyboard=false;focus={};
        auto f=findHit(x,y);
        if(!choice.shown()){
            if(f.key.a==A::Setting&&f.key.j<=-100000&&ctrl){
                auto p=P(f.key.i);changeSetting(p,prefs[p]+(delta>0?1:-1)*(-100000-f.key.j));return;
            }
        }
        for(auto id:{Scroll::Choice,Scroll::Popup,Scroll::Places,Scroll::Left,Scroll::Content,Scroll::Side}){
            auto& sc=scroll(id);
            if(!sc.visible||!sc.box.has(x,y))continue;
            if(choice.shown()&&id!=Scroll::Choice)return;
            if(id==Scroll::Side&&ui.panel!=Panel::None&&ui.rect.has(x,y))return;
            sc.set(sc.pos-float(delta)*.79f);changeHot({});invalidate();return;
        }
        if(isModal(ui.panel)||choice.shown())return;
        int n=(delta>0?1:-1)*(prefs[P::wheelInvert]?-1:1);
        if(f.key.a==A::Seek||ctrl||prefs[P::wheel]==2)seekTo(displayTime+n*prefs[P::skip]*1000,true);
        else if(prefs[P::wheel]==1||f.key.a==A::Volume)changeVolume(prefs[P::volume]+n*prefs[P::volumeStep]);
    }
    void onDrop(const vector<wstring>& files,bool append){
        if(ui.panel==Panel::Playlist){
            for(auto& f:files)if(playable(fileType(f)))playlistFiles.push_back(f);
            invalidate();return;
        }
        if(ui.panel==Panel::Convert&&!exportJob.active()&&!files.empty()){
            convertInput=files[0];convertOutput.clear();invalidate();return;
        }
        bool enqueue=append||ui.panel==Panel::Queue;
        hidePanel(true);loadPaths(files,enqueue);
        if(enqueue)show(Panel::Queue,queueRoot);
    }
