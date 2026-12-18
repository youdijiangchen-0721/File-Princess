procedure RemovePetLinks;
var
  Dir, Path, Target: String;
  Item: TFindRec;
  Shell, Link: Variant;
begin
#ifdef VerifyOnly
  Dir := ExpandConstant('{app}\TestDesktop\');
#else
  Dir := ExpandConstant('{userdesktop}\');
#endif
  Target := ExpandConstant('{app}\File Princess.exe');
  if FindFirst(Dir + '*.lnk', Item) then begin
    try
      Shell := CreateOleObject('WScript.Shell');
      repeat
        Path := Dir + Item.Name;
        try
          Link := Shell.CreateShortcut(Path);
          if CompareText(Link.TargetPath, Target) = 0 then
            if not DeleteFile(Path) then Log('Failed to remove ' + Path);
        except
          Log('Shortcut not readable: ' + Path);
        end;
      until not FindNext(Item);
    finally
      FindClose(Item);
    end;
  end;
end;

function InitializeUninstall: Boolean;
var
  F: TSetupForm;
  Art: TBitmapImage;
  Heading, Body: TNewStaticText;
  Back, Next: TNewButton;
  Folder: TNewEdit;
begin
  Result := False;
  if UninstallSilent then Exit;
  if CheckForMutexes('Local\FilePrincessSetup_{#ProductId}') then begin
    MsgBox('请先关闭安装向导，再继续卸载。', mbError, MB_OK);
    Exit;
  end;
  CreateMutex('Local\FilePrincessRemove_{#ProductId}');
  F := CreateCustomForm(610, 364, False, False);
  try
    F.Caption := '卸载 File Princess';
    F.ClientWidth := ScaleX(610);
    F.ClientHeight := ScaleY(364);
    F.Position := poScreenCenter;
    F.Color := clWhite;
    Art := TBitmapImage.Create(F);
    Art.Parent := F;
    Art.SetBounds(0, 0, ScaleX(190), F.ClientHeight);
    Art.Stretch := True;
    try
      Art.Bitmap.LoadFromFile(ExpandConstant('{app}\uninstall-art.bmp'));
    except
      Log('Portrait unavailable');
    end;
    Heading := TNewStaticText.Create(F);
    Heading.Parent := F;
    Heading.Font.Name := 'Microsoft YaHei UI';
    Heading.Font.Size := 15;
    Heading.Font.Style := [fsBold];
    Heading.Font.Color := $492641;
    Heading.Caption := '要和文件搬运姬告别吗？';
    Heading.Left := ScaleX(216);
    Heading.Top := ScaleY(32);
    Body := TNewStaticText.Create(F);
    Body.Parent := F;
    Body.AutoSize := False;
    Body.WordWrap := True;
    Body.Font.Name := 'Microsoft YaHei UI';
    Body.Font.Size := 10;
    Body.SetBounds(ScaleX(218), ScaleY(88), ScaleX(364), ScaleY(138));
    Body.Caption := '确认卸载后，桌宠会退出。程序、随附素材、桌面和开始菜单快捷方式、开机启动项及注册表设置将被移除。' + #13#10#13#10 + '对原有素材和配置的修改也会删除，请先备份。' + #13#10#13#10 + '安装位置';
    Folder := TNewEdit.Create(F);
    Folder.Parent := F;
    Folder.ReadOnly := True;
    Folder.Text := ExpandConstant('{app}');
    Folder.SetBounds(ScaleX(218), ScaleY(229), ScaleX(360), ScaleY(24));
    Next := TNewButton.Create(F);
    Next.Parent := F;
    Next.Caption := '继续卸载';
    Next.SetBounds(ScaleX(374), ScaleY(302), ScaleX(98), ScaleY(32));
    Next.ModalResult := mrOk;
    Back := TNewButton.Create(F);
    Back.Parent := F;
    Back.Caption := '取消';
    Back.Default := True;
    Back.Cancel := True;
    Back.SetBounds(ScaleX(482), ScaleY(302), ScaleX(96), ScaleY(32));
    Back.ModalResult := mrCancel;
    F.ActiveControl := Back;
    Result := F.ShowModal = mrOk;
  finally
    F.Free;
  end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then begin
    if not StopInstalledPet(ExpandConstant('{app}\File Princess.exe')) then begin
      MsgBox('桌宠尚未退出。请从托盘退出后重新卸载。', mbError, MB_OK);
      Abort;
    end;
    RemovePetLinks;
#ifndef VerifyOnly
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'GlassPet_97A7C6A5');
#endif
  end;
end;
