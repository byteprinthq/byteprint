<?php

namespace Byteprint\Runtime\__NS__;

use Illuminate\Foundation\Http\FormRequest;

/** Checks what was typed on the admin page. Write rules() in a class that extends this one. */
abstract class AdminFormRequest extends FormRequest
{
    /** @return array<string, mixed> */
    abstract public function rules(): array;

    public function authorize(): bool
    {
        return (bool) $this->user()?->root_admin;
    }

    /** @param list<string>|null $only */
    public function normalize(?array $only = null): array
    {
        return $this->only($only ?? array_keys($this->rules()));
    }
}
