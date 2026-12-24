<?php

namespace {appcontext};

use {runtime}\Library;
use Illuminate\Http\JsonResponse;
use Pterodactyl\Models\Server;

class HelloController
{
    /** The panel has already checked that this person may see the server. */
    public function __invoke(Server $server, Library $byteprint): JsonResponse
    {
        return response()->json(['text' => $byteprint->dbGet('{identifier}', 'message', 'Hello').' from '.$server->name]);
    }
}
