        // The panel draws this form under Admin, Extensions, and checks what is typed.
        $this->registerSettings(new ExtensionSettingsDefinition($this->settings(), [
            ExtensionSettingDefinition::make('title', 'title', 'Welcome', ['nullable', 'string', 'max:80'])
                ->label('Title')->frontend(),
            ExtensionSettingDefinition::make('message', 'message', 'Change this text in Admin, Extensions.', ['nullable', 'string', 'max:1000'])
                ->label('Message')->textarea(1000)->help('Leave it empty to show nothing.')->frontend(),
            ExtensionSettingDefinition::make('kind', 'kind', 'info', ['required', 'string'])
                ->label('Kind')->field('select', [
                    ['value' => 'info', 'label' => 'Information'],
                    ['value' => 'success', 'label' => 'Good news'],
                    ['value' => 'warning', 'label' => 'Warning'],
                    ['value' => 'danger', 'label' => 'Urgent'],
                ])->frontend(),
        ]));
