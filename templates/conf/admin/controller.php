<?php

namespace {appcontext}\Admin;

use {runtime}\AdminFormRequest;
use {runtime}\Library;
use Illuminate\Contracts\View\View;
use Illuminate\Http\RedirectResponse;

class PageController
{
    public function __construct(private Library $byteprint)
    {
    }

    /** Opening the page. */
    public function index(): View
    {
        return view('ext-{identifier}::admin.index', ['message' => $this->byteprint->dbGet('{identifier}', 'message', 'Hello')]);
    }

    /** Sending the form with PATCH. post(), put() and delete() work the same way. */
    public function update(MessageRequest $request): RedirectResponse
    {
        $this->byteprint->dbSetMany('{identifier}', $request->normalize());
        $this->byteprint->alert('success', 'Saved.');

        return redirect()->route('extensions.{identifier}.admin.page');
    }
}

class MessageRequest extends AdminFormRequest
{
    public function rules(): array
    {
        return ['message' => ['required', 'string', 'max:120']];
    }
}
