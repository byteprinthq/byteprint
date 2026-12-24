<?php

namespace Pterodactyl\BlueprintFramework\Extensions\{identifier};

use Pterodactyl\Services\Helpers\BlueprintExtensionLibrary;

class CatController
{
    public function show(BlueprintExtensionLibrary $blueprint)
    {
        return ['name' => $blueprint->dbGet('{identifier}', 'cat:name')];
    }
}
