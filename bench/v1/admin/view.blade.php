<form id="config-form" action="" method="POST">
  <script>$('#config-form').on('change', () => {});</script>
  {{ csrf_field() }}
  <div class="row"><div class="col-xs-12 col-md-4"><div class="box box-primary">
    <div class="box-body"><input name="cat:name" value="{{ $name }}" class="form-control"><p>{{ $blueprint->extension('oldcats') ? 'here' : 'gone' }}</p></div>
    <button type="submit" name="_method" value="PATCH" class="btn btn-primary btn-sm">Save</button>
  </div></div></div>
</form>
