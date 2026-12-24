<?php

namespace Pterodactyl\Http\Controllers\Admin\Extensions\{identifier};

use Illuminate\View\View;
use Illuminate\View\Factory as ViewFactory;
use Illuminate\Http\RedirectResponse;
use Pterodactyl\Http\Controllers\Controller;
use Pterodactyl\Http\Requests\Admin\AdminFormRequest;
use Pterodactyl\Contracts\Repository\SettingsRepositoryInterface;
use Pterodactyl\BlueprintFramework\Libraries\ExtensionLibrary\Admin\BlueprintAdminLibrary as BlueprintExtensionLibrary;
use Pterodactyl\Nothing\Here;

class {identifier}ExtensionController extends Controller
{
    public function __construct(private ViewFactory $view, private BlueprintExtensionLibrary $blueprint, private SettingsRepositoryInterface $settings)
    {
    }

    public function index(): View
    {
        return $this->view->make('admin.extensions.{identifier}.index', [
            'name' => $this->settings->get('{identifier}::cat:name', 'Kitty'), 'root' => '/admin/extensions/{identifier}', 'blueprint' => $this->blueprint,
        ]);
    }

    public function update({identifier}SettingsFormRequest $request): RedirectResponse
    {
        foreach ($request->normalize() as $key => $value) {
            $this->settings->set('{identifier}::'.$key, $value);
        }

        return redirect()->route('admin.extensions.{identifier}.index');
    }
}

class {identifier}SettingsFormRequest extends AdminFormRequest
{
    public function rules(): array
    {
        return ['cat:name' => 'string'];
    }
}
