<?php

namespace Byteprint\Admin;

/**
 * When a new version of the panel moves a class to another name, one line here keeps every extension working that knows the old name.
 * If the class is gone altogether, the new name can be a small stand-in of ours in this folder.
 * It cannot give a class back a method that it lost: PHP allows no second version of a class. Such an extension has to be repaired itself.
 */
class Bridge
{
    /** @var array<class-string, class-string> old name => where it is now. Nothing has moved up to panel 2.0. */
    public const array MOVED = [];

    public static function build(): void
    {
        foreach (self::MOVED as $old => $now) {
            if (! class_exists($old) && ! interface_exists($old) && (class_exists($now) || interface_exists($now))) {
                class_alias($now, $old);
            }
        }
    }
}
