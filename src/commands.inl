    enum ShortcutAction {
        JumpBack,JumpForward,BackSmall,ForwardSmall,BackLarge,ForwardLarge,Quieter,Louder,Slower,Faster,NormalSpeed,
        TrackSub,SubOff,TrackAudio,DelaySub,AdvanceSub,DelayAudio,AdvanceAudio,FrameStep,ShowTime,ToggleControls,SeekPercent,ExitPlayer
    };
    void cancelCurrent(){
        if(choice.shown()){choice.clear();focus={};invalidate();return;}
        if(recordingKey>=0){recordingKey=-1;invalidate();return;}
        if(ui.panel==Panel::Browse){browserBack();return;}
        if(ui.panel==Panel::Confirm){
            if(prompt.back!=Panel::None)show(prompt.back,backAnchor,backTab);else hidePanel();return;
        }
        if(ui.panel!=Panel::None){hidePanel();return;}
        if(sideOpen){toggleSide(false);return;}
        if(fullscreen)toggleFull();else if(mini)toggleMini();
    }
    void shutDown(){
        if(exportJob.active()){confirm(tr(L"Conversion in progress"),tr(L"Cancel the conversion and close the player?"),tr(L"The unfinished temporary file will be deleted."),tr(L"Close"),{A::Done,9});return;}
        if(wnd&&!offscreen)DestroyWindow(wnd);
    }
    void doConfirmed(int i){
        switch(i){
            case 1:
                stopPlayback();queue.clear();if(wnd&&!offscreen)SetWindowTextW(wnd,Title);
                if(nav==Nav::Home)refreshSide();
                show(Panel::Queue,queueRoot);break;
            case 2:
                prefs.reset();prefs.set(P::welcome,1);prefs.normalize();applyLanguage();
                for(int n=0;n<int(P::count);n++)toggles[n].direct(float(prefs[P(n)]));
                if(active()){engine.applyRunning(prefs);engine.eq(prefs);}
                syncPalette();pinWindow();resizeWindow();
                show(Panel::Prefs,gearRoot,int(Page::General));notify(tr(L"Default settings restored"));break;
            case 3:prefs.recent.clear();prefs.resume.clear();refreshSide();show(Panel::Prefs,gearRoot,int(Page::Privacy));break;
            case 4:prefs.favorites.clear();refreshSide();show(Panel::Prefs,gearRoot,int(Page::Library));break;
            case 5:keys=defaultKeys;show(Panel::Help);break;
            case 6:exportJob.cancel();show(Panel::Convert);break;
            case 9:exportJob.cancel();shutDown();return;
            default:hidePanel();break;
        }
        dirty();
    }
    void shortcutAction(int code,Box b){
        switch(code){
            case JumpBack:seekTo(displayTime-prefs[P::skip]*1000,true);break;
            case JumpForward:seekTo(displayTime+prefs[P::skip]*1000,true);break;
            case BackSmall:seekTo(displayTime-3000,true);break;
            case ForwardSmall:seekTo(displayTime+3000,true);break;
            case BackLarge:seekTo(displayTime-60000,true);break;
            case ForwardLarge:seekTo(displayTime+60000,true);break;
            case Quieter:changeVolume(prefs[P::volume]-prefs[P::volumeStep]);break;
            case Louder:changeVolume(prefs[P::volume]+prefs[P::volumeStep]);break;
            case Slower:case Faster:case NormalSpeed:
                changeSetting(P::speed,code==NormalSpeed?100:prefs[P::speed]+(code==Faster?10:-10));
                notify(tr(L"Speed   ")+number(prefs[P::speed]/100.,2)+L"×");break;
            case TrackSub:cycleTrack(TrackKind::Sub);break;
            case SubOff:cycleTrack(TrackKind::Sub,true);break;
            case TrackAudio:cycleTrack(TrackKind::Audio);break;
            case DelaySub:case AdvanceSub:case DelayAudio:case AdvanceAudio:{
                auto key=code==DelaySub||code==AdvanceSub?P::subDelay:P::audioDelay;
                changeSetting(key,prefs[key]+(code==AdvanceSub||code==AdvanceAudio?-50:50));
                notify(wstring(key==P::subDelay?tr(L"Subtitles   "):tr(L"Audio   "))+signedNumber(prefs[key])+L" ms");break;
            }
            case FrameStep:engine.step();break;
            case ShowTime:notify(timestamp(displayTime,true)+L"   /   "+timestamp(duration,true));break;
            case ToggleControls:forceBars=!forceBars;lastActivity=now;invalidate();break;
            case ExitPlayer:shutDown();break;
            default:(void)b;break;
        }
    }
    void act(Key key,Box b={},bool ctrl=false,bool shift=false){
        if(!key)return;
        if(!b.valid())b=findBox(key);
        int i=key.i,j=key.j;
        switch(key.a){
            case A::ToggleMenu:togglePopup(Panel::Menu,b);break;
            case A::Minimize:if(wnd&&!offscreen)ShowWindow(wnd,SW_MINIMIZE);break;
            case A::Maximize:
                if(fullscreen)toggleFull();
                else if(wnd&&!offscreen)ShowWindow(wnd,IsZoomed(wnd)?SW_RESTORE:SW_MAXIMIZE);
                break;
            case A::Fullscreen:toggleFull();break;
            case A::Close:shutDown();return;
            case A::Sidebar:toggleSide(!sideOpen);break;
            case A::Folder:browse(Purpose::Media,b);break;
            case A::Video:
                if(ui.panel!=Panel::None){hidePanel();break;}
                if(sideOpen){toggleSide(false);break;}
                if(!active()&&!mini)browse(Purpose::Media,b.center(54,36));
                else if(prefs[P::clickPause]){if(prefs[P::dblFull])clickDeadline=now+min(300u,GetDoubleClickTime());else togglePlay();}
                break;
            case A::Play:togglePlay();break;
            case A::Prev:stepQueue(-1);break;
            case A::Next:stepQueue(1);break;
            case A::Stop:stopPlayback();break;
            case A::Time:show(Panel::Jump,b);break;
            case A::Duration:changeSetting(P::remaining,!prefs[P::remaining]);break;
            case A::Mute:changeSetting(P::mute,!prefs[P::mute]);break;
            case A::Sound:togglePopup(Panel::Tracks,b,1);break;
            case A::Subtitles:togglePopup(Panel::Tracks,b,2);break;
            case A::Gear:togglePopup(Panel::Quick,b,0);break;
            case A::Queue:togglePopup(Panel::Queue,b,0);break;
            case A::Show:show(Panel(i),b,j);break;
            case A::ClosePanel:case A::Cancel:cancelCurrent();break;
            case A::Confirm:{auto action=prompt.yes;act(action);return;}
            case A::Done:doConfirmed(i);break;
            case A::Tab:setTab(i);break;
            case A::Switch:changeSetting(P(i),!prefs[P(i)]);break;
            case A::Setting:if(j>-100000)changeSetting(P(i),j);break;
            case A::Adjust:changeSetting(P(i),prefs[P(i)]+j);break;
            case A::Select:{
                auto values=optionNames(P(i));vector<Option> options;
                for(int n=0;n<int(values.size());n++)options.emplace_back(values[n],Key{A::Setting,i,n},n==prefs[P(i)]);
                presentChoice(b,std::move(options));break;
            }
            case A::Pick:
                if(i>=0&&i<int(choice.options.size())){
                    auto command=choice.options[i].command;Box origin=choice.anchor;
                    choice.clear();focus={};act(command,origin);return;
                }
                break;
            case A::SettingsPage:{
                input(Field::PrefSearch).assign(L"");setTab(i);
                edit=Field::None;scroll(Scroll::Content).pos=0;break;
            }
            case A::Preferences:show(Panel::Prefs,b,i);break;
            case A::Hotkeys:show(Panel::Help,b);break;
            case A::EditKey:recordingKey=recordingKey==i?-1:i;break;
            case A::ResetKeys:confirm(tr(L"Keyboard shortcuts"),tr(L"Restore the default shortcuts?"),tr(L"This will replace your custom shortcuts."),tr(L"Restore"),{A::Done,5});break;
            case A::Edit:focusField(Field(i));break;
            case A::ClearText:input(Field(i)).assign(L"");edited(Field(i));edit=Field(i);break;
            case A::Browse:browse(Purpose(i),b);break;
            case A::ParentDir:goParent();break;
            case A::PrevDir:if(browser.point>0)goFolder(browser.history[--browser.point],false);break;
            case A::NextDir:if(browser.point+1<int(browser.history.size()))goFolder(browser.history[++browser.point],false);break;
            case A::Place:if(i>=0&&i<int(browser.places.size()))goFolder(browser.places[i].second);break;
            case A::Crumb:if(i>=0&&i<int(browser.trail.size()))goFolder(browser.trail[i].second);break;
            case A::File:selectFile(i,ctrl,shift);break;
            case A::FileEnter:selectFile(i,false,false,true);break;
            case A::Accept:acceptDialog();break;
            case A::AllFiles:browser.showAll=!browser.showAll;goFolder(browser.dir,false);break;
            case A::SetRoot:sideKey=i;browse(Purpose::MediaRoot,b,i==1?knownMusic:homeDir);break;
            case A::Disc:optical=drives(true);drive=0;break;
            case A::DiscType:discMode=i;break;
            case A::DiscDrive:{
                if(j==1)drive=i;
                else{
                    vector<Option> o;for(int n=0;n<int(optical.size());n++)o.emplace_back(optical[n].wstring(),Key{A::DiscDrive,n,1},n==drive);
                    presentChoice(b,std::move(o));
                }break;
            }
            case A::OpenRecent:{
                vector<Option> o;
                for(int n=0;n<int(prefs.recent.size());++n)o.emplace_back(displayName(prefs.recent[n]),Key{A::LoadNamed,n});
                if(o.empty())o.emplace_back(prefs[P::recent]?tr(L"No history"):tr(L"Enable history…"),Key{A::Preferences,int(Page::Privacy)});
                presentChoice(b,std::move(o),true);break;
            }
            case A::LoadNamed:
                if(i>=0&&i<int(prefs.recent.size())){auto path=prefs.recent[i];hidePanel(true);loadPaths({path},false,true);}break;
            case A::Profile:{
                vector<Option> o;
                for(int n=0;n<4;++n)o.emplace_back(profileLabel(n),Key{A::SetProfile,n},n==prefs[P::profile]);
                presentChoice(b,std::move(o),ui.panel==Panel::Menu);break;
            }
            case A::SetProfile:applyProfile(i);if(ui.panel==Panel::Menu)hidePanel();break;
            case A::WelcomeNext:
                if(onboarding==0){onboarding=1;ui.tab=1;ui.anchor=b;ui.motion.open(now,ms(418));}
                else hidePanel();break;
            case A::WelcomeBack:onboarding=0;ui.tab=0;ui.anchor=b;ui.motion.open(now,ms(418));break;
            case A::Skip:hidePanel();break;
            case A::Accent:changeSetting(P::accent,i);break;
            case A::Theme:changeSetting(P::theme,i);break;
            case A::TestGlass:testMotion.open(now,ms(418));if(!motion())notify(tr(L"Animations are off."));break;
            case A::SetTrack:chooseTrack(TrackKind(i),j);break;
            case A::AddSub:case A::AddAudio:
                if(!active())notify(tr(L"Open a media file first."),true);
                else browse(key.a==A::AddSub?Purpose::Subtitle:Purpose::Audio,b);break;
            case A::Output:engine.setDevice(i);device=engine.devices[i].id;break;
            case A::RefreshDevices:engine.refreshDevices();device=engine.currentDevice();break;
            case A::QueueItem:
                if(i==queue.index&&active())togglePlay();else playIndex(i);break;
            case A::Remove:
                if(j==1){if(i>=0&&i<int(playlistFiles.size()))playlistFiles.erase(playlistFiles.begin()+i);}
                else removeQueue(i);break;
            case A::Sort:queue.sort(sortDesc);sortDesc=!sortDesc;dirty();break;
            case A::ClearQueue:
                if(queue.count())confirm(tr(L"Clear queue"),tr(L"Remove all items from the queue?"),tr(L"Your files will stay on disk."),tr(L"Clear"),{A::Done,1});break;
            case A::Mark:if(current()&&i>=0&&i<int(current()->marks.size()))seekTo(current()->marks[i].time);break;
            case A::AddMark:addMark();break;
            case A::RemoveMark:if(current()&&i>=0&&i<int(current()->marks.size()))current()->marks.erase(current()->marks.begin()+i);break;
            case A::Chapter:engine.chapter(i);break;
            case A::Favorite:if(queue.valid(i))toggleFavorite(queue.items[i].path);break;
            case A::SavePlaylist:if(queue.count())browse(Purpose::SavePlaylist,b);else notify(tr(L"The queue is empty."));break;
            case A::LoadPlaylist:browse(Purpose::Playlist,b);break;
            case A::SideNav:selectNav(Nav(i));break;
            case A::SideItem:
                if(i>=0&&i<int(sideItems.size())){
                    auto path=sideItems[i];bool wasExpanded=expanded;
                    if(nav==Nav::Home){
                        auto it=std::find_if(queue.items.begin(),queue.items.end(),[&](auto& r){return r.path==path;});
                        if(it!=queue.items.end())playIndex(int(it-queue.items.begin()));
                        else loadPaths({path},ctrl,true);
                    }else if(nav==Nav::Lists)loadPaths({path},false,true);
                    else if(ctrl)loadPaths({path},true);
                    else {
                        vector<wstring> list;int pos=0;
                        for(auto idx:sideVisible){if(i==idx)pos=(int)list.size();list.push_back(sideItems[idx]);}
                        stopPlayback();queue.clear();queue.add(list);playIndex(pos,-1,false,false);
                    }
                    if(wasExpanded&&sideOpen&&!ctrl)toggleSide(false);
                }
                break;
            case A::SideAdd:{
                vector<Option> o={{tr(L"Open file…"),{A::Browse,int(Purpose::Media)}},{tr(L"Add to queue…"),{A::Browse,int(Purpose::Enqueue)}},
                    {tr(L"Create playlist…"),{A::Show,int(Panel::Playlist)}},{tr(L"Load playlist…"),A::LoadPlaylist}};
                if(nav==Nav::Videos||nav==Nav::Music)o.emplace_back(tr(L"Choose folder…"),Key{A::Browse,int(Purpose::Library)});
                o.emplace_back(tr(L"Library settings"),Key{A::Preferences,int(Page::Library)});
                presentChoice(b,std::move(o));break;
            }
            case A::SideExpand:animateLibrary(b,true);expanded=!expanded;scroll(Scroll::Side).pos=0;break;
            case A::SideBack:if(lastNavIndex>0)selectNav(navHistory[--lastNavIndex],false);break;
            case A::SideNext:if(lastNavIndex+1<int(navHistory.size()))selectNav(navHistory[++lastNavIndex],false);break;
            case A::SideView:animateLibrary(b);grid=!grid;scroll(Scroll::Side).pos=0;break;
            case A::SideSearch:sideSearch=true;edit=Field::SideSearch;blink=now;break;
            case A::SideSort:
                sideDesc=!sideDesc;std::stable_sort(sideItems.begin(),sideItems.end(),[](auto& a,auto& c){return natural(displayName(a),displayName(c));});
                filterSide();break;
            case A::MiniPlay:toggleSide(false);break;
            case A::MiniClose:if(mini)toggleMini();else stopPlayback();break;
            case A::MiniMode:if(ui.panel!=Panel::None)hidePanel(true);toggleMini();break;
            case A::ResetSettings:confirm(tr(L"Default settings"),tr(L"Restore the default settings?"),tr(L"This will clear history and saved playback positions."),tr(L"Restore"),{A::Done,2});break;
            case A::ClearHistory:confirm(tr(L"Privacy"),tr(L"Clear history and saved playback positions?"),tr(L"Your files will stay on disk."),tr(L"Clear"),{A::Done,3});break;
            case A::ClearLibrary:confirm(tr(L"Favorites"),tr(L"Clear all favorites?"),tr(L"Your files will stay on disk."),tr(L"Clear"),{A::Done,4});break;
            case A::Snapshot:if(graphics().frame)browse(Purpose::SaveSnapshot,b);else notify(tr(L"No frame to save."));break;
            case A::Info:show(Panel::Info,b);break;
            case A::About:show(Panel::About,b);break;
            case A::ChoosePreset:{
                vector<Option> o;
                for(int n=0;n<int(engine.presets.size());++n)o.emplace_back(engine.presets[n],Key{A::Preset,n},n==eqPreset);
                presentChoice(b,std::move(o));break;
            }
            case A::Preset:engine.preset(i,prefs);eqPreset=i;dirty();break;
            case A::ResetVideo:
                resetRange({P::fit,P::rotate,P::flip,P::zoom,P::bright,P::contrastVideo,P::saturation,P::gamma,P::deinterlace});
                engine.adjust(prefs);engine.deinterlace(false);break;
            case A::ResetAudio:
                resetRange({P::eqOn,P::eqGain,P::audioLang,P::soundChannel,P::audioDelay,P::startVolume,P::boost,P::rememberVolume});
                prefs.eq.fill(0);eqPreset=-1;prefs.normalize();engine.volume(prefs);engine.eq(prefs);engine.channel(0);engine.delays(prefs);break;
            case A::ResetSubs:
                resetRange({P::subSize,P::subBold,P::subBack,P::subColor,P::subOpacity,P::subOutline,P::subPosition});notify(tr(L"The style will apply when you open a file."));break;
            case A::ResetAppearance:
                resetRange({P::motion,P::sheen,P::glassPower,P::motionTime,P::accent,P::contrast,P::theme,P::uiScale});syncPalette();resizeWindow();break;
            case A::TogglePin:changeSetting(P::alwaysTop,!prefs[P::alwaysTop]);break;
            case A::Repeat:changeSetting(P::repeat,(prefs[P::repeat]+1)%3);notify(optionLabel(P::repeat,prefs[P::repeat]));break;
            case A::Shuffle:changeSetting(P::shuffle,!prefs[P::shuffle]);break;
            case A::Format:
                if(j==1){conversion=i;convertOutput.clear();}
                else presentChoice(b,{{L"MP4   ·   H.264 + AAC",{A::Format,0,1},conversion==0},
                    {L"MP3   ·   192 kb/s",{A::Format,1,1},conversion==1},{L"WAV",{A::Format,2,1},conversion==2}});
                break;
            case A::CancelExport:confirm(tr(L"Cancel conversion"),tr(L"Stop converting this file?"),tr(L"The unfinished temporary file will be deleted."),tr(L"Stop conversion"),{A::Done,6});break;
            case A::StartMatch:if(queue.count())browse(Purpose::SubFolder,b);else notify(tr(L"Add files to the queue first."),true);break;
            case A::ApproveMatch:if(i>=0&&i<int(matches.size()))matches[i].enabled=!matches[i].enabled;break;
            case A::IntervalA:setInterval(false);break;
            case A::IntervalB:setInterval(true);break;
            case A::IntervalClear:aTime=bTime=-1;notify(tr(L"A-B loop off"));break;
            case A::ChooseSleep:{
                vector<Option> o={{tr(L"Off"),{A::SetSleep,0},sleepUntil<=0}};
                for(int n:{5,10,15,20,30,45,60,90,120})o.emplace_back(to_wstring(n)+L" min",Key{A::SetSleep,n});
                presentChoice(b,std::move(o));break;
            }
            case A::SetSleep:sleepUntil=i?now+i*60000.:0;break;
            case A::Reload:reloadMedia();break;
            case A::Action:shortcutAction(i,b);break;
            default:break;
        }
        invalidate();
    }
